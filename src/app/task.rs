//! Bridge between the immediate-mode UI thread and Tokio.
//!
//! The UI never blocks: work is spawned on the runtime with [`Spawner`] and
//! the returned [`Pending`] handle is polled once per frame. When a task
//! finishes it requests a repaint, so idle CPU usage stays at zero.

use std::future::Future;

use tokio::runtime::Handle;
use tokio::sync::oneshot;

/// Spawns futures on the Tokio runtime and wakes the UI on completion.
#[derive(Clone)]
pub struct Spawner {
    rt: Handle,
    egui: egui::Context,
}

impl Spawner {
    pub fn new(rt: Handle, egui: egui::Context) -> Self {
        Self { rt, egui }
    }

    /// Runs `fut` in the background and returns a handle to its result.
    pub fn spawn<T, F>(&self, fut: F) -> Pending<T>
    where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
    {
        let (tx, rx) = oneshot::channel();
        let egui = self.egui.clone();
        self.rt.spawn(async move {
            let value = fut.await;
            // The receiver may be gone if the page was closed; that's fine.
            let _ = tx.send(value);
            egui.request_repaint();
        });
        Pending { rx }
    }

    /// Fire-and-forget background work.
    pub fn detach<F>(&self, fut: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let egui = self.egui.clone();
        self.rt.spawn(async move {
            fut.await;
            egui.request_repaint();
        });
    }

    /// Blocks the current thread until `fut` completes. Only for start-up
    /// and tests — never call from the UI thread during a frame.
    pub fn block_on<F: Future>(&self, fut: F) -> F::Output {
        self.rt.block_on(fut)
    }
}

/// Handle to a background computation.
#[derive(Debug)]
pub struct Pending<T> {
    rx: oneshot::Receiver<T>,
}

/// Result of polling a [`Pending`].
#[derive(Debug, PartialEq, Eq)]
pub enum Poll<T> {
    Ready(T),
    Waiting,
    /// The task panicked or was cancelled.
    Lost,
}

impl<T> Pending<T> {
    /// Non-blocking check for the result.
    pub fn poll(&mut self) -> Poll<T> {
        match self.rx.try_recv() {
            Ok(v) => Poll::Ready(v),
            Err(oneshot::error::TryRecvError::Empty) => Poll::Waiting,
            Err(oneshot::error::TryRecvError::Closed) => Poll::Lost,
        }
    }
}

/// Polls an optional pending slot; clears it and returns the value once ready.
/// A lost task is reported as `Some(Err(..))` when `T` is a `Result`, so the
/// helper is generic over a fallback constructor.
pub fn take_ready<T>(slot: &mut Option<Pending<T>>, on_lost: impl FnOnce() -> T) -> Option<T> {
    let pending = slot.as_mut()?;
    match pending.poll() {
        Poll::Ready(v) => {
            *slot = None;
            Some(v)
        }
        Poll::Waiting => None,
        Poll::Lost => {
            *slot = None;
            Some(on_lost())
        }
    }
}

/// Convenience for the common `Option<Pending<anyhow::Result<T>>>` slot.
pub fn take_result<T>(slot: &mut Option<Pending<anyhow::Result<T>>>) -> Option<anyhow::Result<T>> {
    take_ready(slot, || {
        Err(anyhow::anyhow!("background task was cancelled"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawned_result_is_delivered() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let spawner = Spawner::new(rt.handle().clone(), egui::Context::default());
        let mut slot = Some(spawner.spawn(async { 41 + 1 }));
        // Drive the runtime until the task completes.
        rt.block_on(async { tokio::task::yield_now().await });
        let mut value = None;
        for _ in 0..100 {
            if let Some(v) = take_ready(&mut slot, || -1) {
                value = Some(v);
                break;
            }
            rt.block_on(async { tokio::task::yield_now().await });
        }
        assert_eq!(value, Some(42));
        assert!(slot.is_none());
    }
}
