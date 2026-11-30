//! Lazy, size-limited texture cache for local images (avatars, weapon art).
//!
//! Images are decoded off the UI thread and downscaled so that a folder of
//! large screenshots cannot blow up memory usage.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{ColorImage, TextureHandle, TextureOptions};

use crate::app::task::{Pending, Poll, Spawner};

/// Longest edge of decoded images, in pixels.
pub const MAX_EDGE: u32 = 512;

enum Entry {
    Loading(Pending<Result<ColorImage, String>>),
    Ready(TextureHandle),
    Failed,
}

/// Cache keyed by file path.
#[derive(Default)]
pub struct ImageCache {
    entries: HashMap<PathBuf, Entry>,
}

impl ImageCache {
    /// Returns the texture for `path`, starting a background load on first
    /// use. `None` while loading or when the file could not be decoded.
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        spawner: &Spawner,
        path: &Path,
    ) -> Option<TextureHandle> {
        if path.as_os_str().is_empty() {
            return None;
        }
        let entry = self.entries.entry(path.to_owned()).or_insert_with(|| {
            let owned = path.to_owned();
            Entry::Loading(spawner.spawn(async move {
                tokio::task::spawn_blocking(move || decode(&owned))
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r)
            }))
        });
        if let Entry::Loading(pending) = entry {
            match pending.poll() {
                Poll::Ready(Ok(image)) => {
                    let name = path.to_string_lossy();
                    *entry = Entry::Ready(ctx.load_texture(name, image, TextureOptions::LINEAR));
                }
                Poll::Ready(Err(e)) => {
                    tracing::warn!("could not load image {}: {e}", path.display());
                    *entry = Entry::Failed;
                }
                Poll::Lost => *entry = Entry::Failed,
                Poll::Waiting => {}
            }
        }
        match entry {
            Entry::Ready(tex) => Some(tex.clone()),
            _ => None,
        }
    }

    /// Forgets the entry for `path` (e.g. after the user picked a new file).
    pub fn invalidate(&mut self, path: &Path) {
        self.entries.remove(path);
    }

    /// Drops every texture. Returns how many entries were removed.
    pub fn clear(&mut self) -> usize {
        let n = self.entries.len();
        self.entries.clear();
        n
    }
}

/// Decodes and downsizes an image file.
pub fn decode(path: &Path) -> Result<ColorImage, String> {
    const MAX_FILE: u64 = 20 * 1024 * 1024;
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_FILE {
        return Err("image file is too large".into());
    }
    let img = image::open(path).map_err(|e| e.to_string())?;
    let img = if img.width() > MAX_EDGE || img.height() > MAX_EDGE {
        img.thumbnail(MAX_EDGE, MAX_EDGE)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_downscales_large_images() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.png");
        image::RgbaImage::new(1024, 256).save(&path).unwrap();
        let img = decode(&path).unwrap();
        assert_eq!(img.size, [512, 128]);
    }

    #[test]
    fn decode_reports_missing_files() {
        assert!(decode(Path::new("/definitely/not/here.png")).is_err());
    }
}
