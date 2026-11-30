//! Animation helpers. All animations respect the user's "animations" setting
//! and only request repaints while something is actually moving.

/// Cubic ease-out: fast start, gentle stop.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// A fade + slide transition started at a point in time.
#[derive(Debug, Clone, Copy)]
pub struct Transition {
    started: f64,
    duration: f32,
}

impl Transition {
    pub const fn new(started: f64, duration: f32) -> Self {
        Self { started, duration }
    }

    /// Restarts the transition at `now`.
    pub fn restart(&mut self, now: f64) {
        self.started = now;
    }

    /// Eased progress in `0..=1`.
    pub fn progress(&self, now: f64) -> f32 {
        if self.duration <= 0.0 {
            return 1.0;
        }
        ease_out_cubic(((now - self.started) as f32 / self.duration).clamp(0.0, 1.0))
    }

    /// Applies opacity + vertical slide to `ui` and keeps repainting until
    /// done. Returns the progress.
    pub fn apply(&self, ui: &mut egui::Ui, enabled: bool) -> f32 {
        if !enabled {
            return 1.0;
        }
        let now = ui.input(|i| i.time);
        let t = self.progress(now);
        if t < 1.0 {
            ui.set_opacity(t);
            ui.add_space((1.0 - t) * 14.0);
            ui.ctx().request_repaint();
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_bounds() {
        assert!(ease_out_cubic(0.0).abs() < f32::EPSILON);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < f32::EPSILON);
        assert!(ease_out_cubic(0.5) > 0.5);
        assert!((ease_out_cubic(2.0) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn transition_progress() {
        let t = Transition::new(10.0, 0.5);
        assert!(t.progress(10.0) < 0.01);
        assert!((t.progress(10.5) - 1.0).abs() < f32::EPSILON);
        assert!((Transition::new(0.0, 0.0).progress(0.0) - 1.0).abs() < f32::EPSILON);
    }
}
