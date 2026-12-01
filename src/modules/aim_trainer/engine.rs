//! Deterministic aim trainer engine.
//!
//! Coordinates are pixels relative to the arena's top-left corner. Target
//! radii are configured as a fraction of the arena's shorter side so the
//! difficulty does not depend on window size.

use chrono::{DateTime, Utc};
use egui::{Pos2, Vec2, pos2, vec2};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::models::{AimModeKind, AimSessionRecord};

/// Seconds of countdown before a drill starts.
pub const COUNTDOWN: f64 = 3.0;
/// Hard cap on any session length (seconds).
pub const MAX_SESSION: f64 = 300.0;
/// Rounds in the reaction test.
pub const REACTION_ROUNDS: u32 = 5;
/// Sampling interval of the tracking drill (seconds).
pub const TRACKING_TICK: f64 = 0.1;

/// Tunable parameters of a drill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModeConfig {
    pub kind: AimModeKind,
    /// Session length in seconds (`None`: until goal / lives run out).
    pub duration: Option<f64>,
    /// Finish after this many hits.
    pub hit_goal: Option<u32>,
    /// Target radius as a fraction of the arena's shorter side.
    pub radius: f32,
    /// Targets shrink to this radius over their lifetime (`None`: no shrink).
    pub min_radius: Option<f32>,
    /// Seconds before a target expires (counted as a miss).
    pub lifetime: Option<f64>,
    /// Targets on screen at the same time.
    pub simultaneous: usize,
    /// Target speed as arena-short-sides per second (0 = static).
    pub speed: f32,
    /// Lives; expiring targets cost one.
    pub lives: Option<u32>,
    /// Points subtracted for a missed click.
    pub miss_penalty: u32,
}

impl ModeConfig {
    /// Built-in presets for every mode.
    pub fn preset(kind: AimModeKind) -> Self {
        let base = Self {
            kind,
            duration: None,
            hit_goal: None,
            radius: 0.035,
            min_radius: None,
            lifetime: None,
            simultaneous: 1,
            speed: 0.0,
            lives: None,
            miss_penalty: 0,
        };
        match kind {
            AimModeKind::Reaction => Self {
                hit_goal: Some(REACTION_ROUNDS),
                ..base
            },
            AimModeKind::Flick => Self {
                hit_goal: Some(30),
                radius: 0.035,
                ..base
            },
            AimModeKind::Tracking => Self {
                duration: Some(30.0),
                radius: 0.05,
                speed: 0.35,
                ..base
            },
            AimModeKind::Precision => Self {
                hit_goal: Some(20),
                radius: 0.03,
                min_radius: Some(0.012),
                lifetime: Some(2.5),
                miss_penalty: 50,
                ..base
            },
            AimModeKind::Speed => Self {
                duration: Some(30.0),
                radius: 0.032,
                lifetime: Some(1.2),
                simultaneous: 3,
                miss_penalty: 10,
                ..base
            },
            AimModeKind::Endless => Self {
                radius: 0.034,
                lifetime: Some(2.0),
                lives: Some(3),
                ..base
            },
            AimModeKind::Custom => Self {
                duration: Some(45.0),
                radius: 0.035,
                lifetime: Some(2.0),
                simultaneous: 2,
                speed: 0.1,
                ..base
            },
        }
    }

    /// Clamps user supplied custom values into sane ranges.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.radius = self.radius.clamp(0.008, 0.12);
        self.simultaneous = self.simultaneous.clamp(1, 8);
        self.speed = self.speed.clamp(0.0, 1.5);
        self.duration = self.duration.map(|d| d.clamp(5.0, MAX_SESSION));
        self.lifetime = self.lifetime.map(|l| l.clamp(0.3, 10.0));
        self
    }
}

/// A target on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub id: u64,
    pub pos: Pos2,
    pub vel: Vec2,
    pub spawned_at: f64,
    /// Current radius in pixels.
    pub radius: f32,
    /// Radius at spawn, in pixels.
    pub base_radius: f32,
}

/// Reaction test sub-state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReactionState {
    /// Waiting for the signal, which fires at `go_at`.
    Waiting { go_at: f64 },
    /// Signal shown since `since`.
    Go { since: f64 },
    /// Clicked too early; resumes waiting at `until`.
    FalseStart { until: f64 },
}

/// Session lifecycle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    Countdown { ends_at: f64 },
    Running,
    Finished,
}

/// Result of a click.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClickOutcome {
    Hit { points: u32, reaction_ms: f64 },
    Miss,
    FalseStart,
    Ignored,
}

/// A running drill.
#[derive(Debug, Clone)]
pub struct AimSession {
    pub config: ModeConfig,
    rng: StdRng,
    phase: Phase,
    arena: Vec2,
    started_at: f64,
    last_update: f64,
    targets: Vec<Target>,
    next_id: u64,
    pub hits: u32,
    pub misses: u32,
    pub combo: u32,
    pub best_combo: u32,
    pub score: u32,
    reaction_times: Vec<f64>,
    pub lives_left: Option<u32>,
    reaction: ReactionState,
    tracking_accum: f64,
    /// Current lifetime (Endless shortens it as the score grows).
    lifetime: Option<f64>,
}

impl AimSession {
    /// Creates a session; the countdown starts at `now`.
    pub fn new(config: ModeConfig, seed: u64, now: f64, arena: Vec2) -> Self {
        let config = config.sanitized();
        let mut rng = StdRng::seed_from_u64(seed);
        let reaction = ReactionState::Waiting {
            go_at: now + rng.random_range(1.2..3.5),
        };
        let phase = if config.kind == AimModeKind::Reaction {
            Phase::Running
        } else {
            Phase::Countdown {
                ends_at: now + COUNTDOWN,
            }
        };
        Self {
            config,
            rng,
            phase,
            arena: arena.max(vec2(100.0, 100.0)),
            started_at: if config.kind == AimModeKind::Reaction {
                now
            } else {
                now + COUNTDOWN
            },
            last_update: now,
            targets: Vec::new(),
            next_id: 0,
            hits: 0,
            misses: 0,
            combo: 0,
            best_combo: 0,
            score: 0,
            reaction_times: Vec::new(),
            lives_left: config.lives,
            reaction,
            tracking_accum: 0.0,
            lifetime: config.lifetime,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    pub fn reaction_state(&self) -> ReactionState {
        self.reaction
    }

    pub fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// Seconds since the drill (not the countdown) started.
    pub fn elapsed(&self, now: f64) -> f64 {
        (now - self.started_at).max(0.0)
    }

    /// Remaining seconds for timed drills.
    pub fn remaining(&self, now: f64) -> Option<f64> {
        self.config
            .duration
            .map(|d| (d - self.elapsed(now)).max(0.0))
    }

    /// Hits / (hits + misses), 0–1.
    pub fn accuracy(&self) -> f64 {
        let total = self.hits + self.misses;
        if total == 0 {
            0.0
        } else {
            f64::from(self.hits) / f64::from(total)
        }
    }

    /// Mean reaction / time-to-hit in ms.
    pub fn avg_reaction_ms(&self) -> f64 {
        if self.reaction_times.is_empty() {
            0.0
        } else {
            self.reaction_times.iter().sum::<f64>() / self.reaction_times.len() as f64
        }
    }

    fn radius_px(&self, fraction: f32) -> f32 {
        fraction * self.arena.x.min(self.arena.y)
    }

    /// Updates the arena size, rescaling existing targets.
    pub fn set_arena(&mut self, size: Vec2) {
        let size = size.max(vec2(100.0, 100.0));
        if (size - self.arena).length() < 0.5 {
            return;
        }
        let sx = size.x / self.arena.x;
        let sy = size.y / self.arena.y;
        let scale = size.x.min(size.y) / self.arena.x.min(self.arena.y);
        for t in &mut self.targets {
            t.pos = pos2(t.pos.x * sx, t.pos.y * sy);
            t.radius *= scale;
            t.base_radius *= scale;
            t.vel *= scale;
        }
        self.arena = size;
    }

    fn spawn_target(&mut self, now: f64) {
        let radius = self.radius_px(self.config.radius);
        let margin = radius + 4.0;
        let mut pos = pos2(self.arena.x / 2.0, self.arena.y / 2.0);
        for _ in 0..12 {
            let candidate = pos2(
                self.rng
                    .random_range(margin..(self.arena.x - margin).max(margin + 1.0)),
                self.rng
                    .random_range(margin..(self.arena.y - margin).max(margin + 1.0)),
            );
            pos = candidate;
            let overlaps = self
                .targets
                .iter()
                .any(|t| t.pos.distance(candidate) < t.radius + radius + 8.0);
            if !overlaps {
                break;
            }
        }
        let speed = self.config.speed * self.arena.x.min(self.arena.y);
        let angle = self.rng.random_range(0.0..std::f32::consts::TAU);
        self.targets.push(Target {
            id: self.next_id,
            pos,
            vel: Vec2::angled(angle) * speed,
            spawned_at: now,
            radius,
            base_radius: radius,
        });
        self.next_id += 1;
    }

    fn register_miss(&mut self) {
        self.misses += 1;
        self.combo = 0;
        self.score = self.score.saturating_sub(self.config.miss_penalty);
    }

    fn register_hit(&mut self, reaction_ms: f64) -> u32 {
        self.hits += 1;
        self.combo += 1;
        self.best_combo = self.best_combo.max(self.combo);
        let speed_bonus = ((1000.0 - reaction_ms).max(0.0) / 10.0) as u32;
        let points = 100 + self.combo.min(50) * 5 + speed_bonus;
        self.score += points;
        if reaction_ms > 0.0 {
            self.reaction_times.push(reaction_ms);
        }
        points
    }

    fn finish(&mut self) {
        self.phase = Phase::Finished;
        self.targets.clear();
    }

    /// Advances the simulation to `now`. `cursor` is the pointer position in
    /// arena coordinates (used by the tracking drill).
    pub fn update(&mut self, now: f64, cursor: Option<Pos2>) {
        let dt = (now - self.last_update).clamp(0.0, 0.25);
        self.last_update = now;
        match self.phase {
            Phase::Finished => return,
            Phase::Countdown { ends_at } => {
                if now < ends_at {
                    return;
                }
                self.phase = Phase::Running;
            }
            Phase::Running => {}
        }

        // Finish conditions.
        let elapsed = self.elapsed(now);
        let timed_out = self.config.duration.is_some_and(|d| elapsed >= d);
        let goal_reached = self.config.hit_goal.is_some_and(|g| self.hits >= g);
        let dead = self.lives_left == Some(0);
        if timed_out || goal_reached || dead || elapsed >= MAX_SESSION {
            self.finish();
            return;
        }

        if self.config.kind == AimModeKind::Reaction {
            self.update_reaction(now);
            return;
        }

        // Move, shrink and expire targets.
        let arena = self.arena;
        let min_radius = self.config.min_radius.map(|r| self.radius_px(r));
        let lifetime = self.lifetime;
        let mut expired = 0;
        self.targets.retain_mut(|t| {
            t.pos += t.vel * dt as f32;
            if t.pos.x < t.radius || t.pos.x > arena.x - t.radius {
                t.vel.x = -t.vel.x;
                t.pos.x = t.pos.x.clamp(t.radius, arena.x - t.radius);
            }
            if t.pos.y < t.radius || t.pos.y > arena.y - t.radius {
                t.vel.y = -t.vel.y;
                t.pos.y = t.pos.y.clamp(t.radius, arena.y - t.radius);
            }
            if let Some(life) = lifetime {
                let age = now - t.spawned_at;
                if let Some(min_r) = min_radius {
                    let k = (age / life).clamp(0.0, 1.0) as f32;
                    t.radius = t.base_radius + (min_r - t.base_radius) * k;
                }
                if age >= life {
                    expired += 1;
                    return false;
                }
            }
            true
        });
        for _ in 0..expired {
            self.register_miss();
            if let Some(lives) = self.lives_left.as_mut() {
                *lives = lives.saturating_sub(1);
            }
        }

        if self.config.kind == AimModeKind::Tracking {
            self.update_tracking(dt, cursor);
        }

        while self.targets.len() < self.config.simultaneous {
            self.spawn_target(now);
        }
    }

    fn update_reaction(&mut self, now: f64) {
        match self.reaction {
            ReactionState::Waiting { go_at } if now >= go_at => {
                self.reaction = ReactionState::Go { since: go_at };
            }
            ReactionState::FalseStart { until } if now >= until => {
                self.reaction = ReactionState::Waiting {
                    go_at: now + self.rng.random_range(1.2..3.5),
                };
            }
            _ => {}
        }
    }

    fn update_tracking(&mut self, dt: f64, cursor: Option<Pos2>) {
        // Random gentle direction changes keep the target unpredictable.
        if let Some(t) = self.targets.first_mut()
            && self.rng.random_bool((dt * 0.8).clamp(0.0, 1.0))
        {
            let speed = t.vel.length();
            let angle = t.vel.angle() + self.rng.random_range(-1.2..1.2);
            t.vel = Vec2::angled(angle) * speed;
        }
        self.tracking_accum += dt;
        while self.tracking_accum >= TRACKING_TICK {
            self.tracking_accum -= TRACKING_TICK;
            let on_target = match (cursor, self.targets.first()) {
                (Some(c), Some(t)) => c.distance(t.pos) <= t.radius,
                _ => false,
            };
            if on_target {
                self.hits += 1;
                self.combo += 1;
                self.best_combo = self.best_combo.max(self.combo);
                self.score += 10 + self.combo.min(100) / 5;
            } else {
                self.misses += 1;
                self.combo = 0;
            }
        }
    }

    /// Handles a click at `pos` (arena coordinates).
    pub fn click(&mut self, now: f64, pos: Pos2) -> ClickOutcome {
        if self.phase != Phase::Running {
            return ClickOutcome::Ignored;
        }
        match self.config.kind {
            AimModeKind::Reaction => self.click_reaction(now),
            // Tracking is scored by hovering, clicks do nothing.
            AimModeKind::Tracking => ClickOutcome::Ignored,
            _ => {
                // Hit the closest target under the cursor.
                let hit = self
                    .targets
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.pos.distance(pos) <= t.radius)
                    .min_by(|a, b| a.1.pos.distance(pos).total_cmp(&b.1.pos.distance(pos)))
                    .map(|(i, _)| i);
                if let Some(i) = hit {
                    let target = self.targets.swap_remove(i);
                    let reaction_ms = (now - target.spawned_at) * 1000.0;
                    let points = self.register_hit(reaction_ms);
                    if self.config.kind == AimModeKind::Endless {
                        // Faster and faster: lifetime −2% per hit (≥0.6s),
                        // an extra target every 15 hits (≤4).
                        self.lifetime = self.lifetime.map(|l| (l * 0.98).max(0.6));
                        self.config.simultaneous = (1 + self.hits as usize / 15).min(4);
                    }
                    self.spawn_target(now);
                    while self.targets.len() > self.config.simultaneous {
                        self.targets.remove(0);
                    }
                    ClickOutcome::Hit {
                        points,
                        reaction_ms,
                    }
                } else {
                    self.register_miss();
                    ClickOutcome::Miss
                }
            }
        }
    }

    fn click_reaction(&mut self, now: f64) -> ClickOutcome {
        match self.reaction {
            ReactionState::Go { since } => {
                let reaction_ms = (now - since) * 1000.0;
                self.hits += 1;
                self.combo += 1;
                self.best_combo = self.best_combo.max(self.combo);
                self.reaction_times.push(reaction_ms);
                // 150 ms → 1000 pts, 650 ms+ → 0 pts.
                let points = (1000.0 - ((reaction_ms - 150.0).max(0.0) * 2.0)).max(0.0) as u32;
                self.score += points;
                self.reaction = ReactionState::Waiting {
                    go_at: now + self.rng.random_range(1.2..3.5),
                };
                ClickOutcome::Hit {
                    points,
                    reaction_ms,
                }
            }
            ReactionState::Waiting { .. } => {
                self.misses += 1;
                self.combo = 0;
                self.reaction = ReactionState::FalseStart { until: now + 1.0 };
                ClickOutcome::FalseStart
            }
            ReactionState::FalseStart { .. } => ClickOutcome::Ignored,
        }
    }

    /// Converts the session into a persistable record.
    pub fn to_record(&self, now: f64, played_at: DateTime<Utc>) -> AimSessionRecord {
        AimSessionRecord {
            id: 0,
            played_at,
            mode: self.config.kind,
            score: self.score,
            hits: self.hits,
            misses: self.misses,
            accuracy: self.accuracy(),
            avg_reaction_ms: self.avg_reaction_ms(),
            best_combo: self.best_combo,
            duration_secs: self.elapsed(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARENA: Vec2 = vec2(800.0, 600.0);

    /// Runs the countdown and returns the time the drill started.
    fn start(session: &mut AimSession) -> f64 {
        let t = COUNTDOWN + 0.01;
        session.update(t, None);
        assert_eq!(session.phase(), Phase::Running);
        t
    }

    #[test]
    fn countdown_blocks_clicks() {
        let mut s = AimSession::new(ModeConfig::preset(AimModeKind::Flick), 1, 0.0, ARENA);
        assert_eq!(s.click(0.5, pos2(10.0, 10.0)), ClickOutcome::Ignored);
        s.update(1.0, None);
        assert!(matches!(s.phase(), Phase::Countdown { .. }));
        assert_eq!(s.targets().len(), 0);
    }

    #[test]
    fn flick_completes_after_goal() {
        let mut s = AimSession::new(ModeConfig::preset(AimModeKind::Flick), 7, 0.0, ARENA);
        let mut now = start(&mut s);
        for _ in 0..30 {
            now += 0.3;
            s.update(now, None);
            let target = s.targets()[0];
            assert!(matches!(s.click(now, target.pos), ClickOutcome::Hit { .. }));
        }
        s.update(now + 0.01, None);
        assert!(s.is_finished());
        assert_eq!(s.hits, 30);
        assert_eq!(s.best_combo, 30);
        assert!((s.accuracy() - 1.0).abs() < f64::EPSILON);
        assert!((s.avg_reaction_ms() - 300.0).abs() < 1.0);
    }

    #[test]
    fn misses_reset_combo() {
        let mut s = AimSession::new(ModeConfig::preset(AimModeKind::Flick), 3, 0.0, ARENA);
        let now = start(&mut s);
        let t = s.targets()[0];
        s.click(now + 0.2, t.pos);
        assert_eq!(s.combo, 1);
        // Click far away from any target.
        let far = pos2(
            if t.pos.x > 400.0 { 1.0 } else { 799.0 },
            if t.pos.y > 300.0 { 1.0 } else { 599.0 },
        );
        let far_from_new = s.targets().iter().all(|t| t.pos.distance(far) > t.radius);
        if far_from_new {
            assert_eq!(s.click(now + 0.3, far), ClickOutcome::Miss);
            assert_eq!(s.combo, 0);
            assert_eq!(s.best_combo, 1);
        }
    }

    #[test]
    fn speed_mode_expires_targets_and_times_out() {
        let mut s = AimSession::new(ModeConfig::preset(AimModeKind::Speed), 5, 0.0, ARENA);
        let mut now = start(&mut s);
        assert_eq!(s.targets().len(), 3);
        // Let the targets expire.
        for _ in 0..15 {
            now += 0.1;
            s.update(now, None);
        }
        assert_eq!(s.misses, 3);
        while !s.is_finished() {
            now += 0.2;
            s.update(now, None);
        }
        assert!(s.elapsed(now) >= 30.0);
    }

    #[test]
    fn endless_ends_when_lives_run_out() {
        let mut s = AimSession::new(ModeConfig::preset(AimModeKind::Endless), 9, 0.0, ARENA);
        let mut now = start(&mut s);
        while !s.is_finished() && now < 100.0 {
            now += 0.1;
            s.update(now, None);
        }
        assert!(s.is_finished());
        assert_eq!(s.lives_left, Some(0));
        assert_eq!(s.misses, 3);
    }

    #[test]
    fn precision_targets_shrink() {
        let mut s = AimSession::new(ModeConfig::preset(AimModeKind::Precision), 2, 0.0, ARENA);
        let now = start(&mut s);
        let r0 = s.targets()[0].radius;
        s.update(now + 1.5, None);
        assert!(s.targets()[0].radius < r0);
    }

    #[test]
    fn tracking_scores_while_hovering() {
        let mut s = AimSession::new(ModeConfig::preset(AimModeKind::Tracking), 4, 0.0, ARENA);
        let mut now = start(&mut s);
        for _ in 0..50 {
            now += 0.02;
            let cursor = s.targets().first().map(|t| t.pos);
            s.update(now, cursor);
        }
        assert!(s.hits >= 8, "hits = {}", s.hits);
        // Now look away.
        for _ in 0..20 {
            now += 0.05;
            s.update(now, Some(pos2(-100.0, -100.0)));
        }
        assert!(s.misses >= 8);
        assert_eq!(s.click(now, pos2(0.0, 0.0)), ClickOutcome::Ignored);
    }

    #[test]
    fn reaction_test_flow() {
        let mut s = AimSession::new(ModeConfig::preset(AimModeKind::Reaction), 11, 0.0, ARENA);
        let mut now = 0.0;
        // Early click is a false start.
        assert_eq!(s.click(0.1, Pos2::ZERO), ClickOutcome::FalseStart);
        assert_eq!(s.misses, 1);
        for _ in 0..REACTION_ROUNDS {
            loop {
                now += 0.01;
                s.update(now, None);
                if matches!(s.reaction_state(), ReactionState::Go { .. }) {
                    break;
                }
            }
            match s.click(now + 0.25, Pos2::ZERO) {
                ClickOutcome::Hit { reaction_ms, .. } => assert!(reaction_ms >= 250.0),
                other => panic!("unexpected {other:?}"),
            }
            now += 0.25;
        }
        s.update(now + 0.01, None);
        assert!(s.is_finished());
        assert_eq!(s.hits, REACTION_ROUNDS);
        let rec = s.to_record(now, Utc::now());
        assert_eq!(rec.mode, AimModeKind::Reaction);
        assert!(rec.avg_reaction_ms >= 250.0);
    }

    #[test]
    fn resizing_rescales_targets() {
        let mut s = AimSession::new(ModeConfig::preset(AimModeKind::Flick), 1, 0.0, ARENA);
        start(&mut s);
        let before = s.targets()[0];
        s.set_arena(ARENA * 2.0);
        let after = s.targets()[0];
        assert!((after.pos.x - before.pos.x * 2.0).abs() < 1e-3);
        assert!((after.radius - before.radius * 2.0).abs() < 1e-3);
    }

    #[test]
    fn custom_config_is_sanitized() {
        let cfg = ModeConfig {
            radius: 5.0,
            simultaneous: 100,
            duration: Some(1.0),
            ..ModeConfig::preset(AimModeKind::Custom)
        }
        .sanitized();
        assert!(cfg.radius <= 0.12);
        assert_eq!(cfg.simultaneous, 8);
        assert_eq!(cfg.duration, Some(5.0));
    }

    #[test]
    fn same_seed_same_targets() {
        let mut a = AimSession::new(ModeConfig::preset(AimModeKind::Speed), 42, 0.0, ARENA);
        let mut b = AimSession::new(ModeConfig::preset(AimModeKind::Speed), 42, 0.0, ARENA);
        start(&mut a);
        start(&mut b);
        assert_eq!(a.targets(), b.targets());
    }
}
