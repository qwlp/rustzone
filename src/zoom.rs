//! A short, non-overshooting ease for whole-window wheel zoom.

const DURATION: f32 = 0.12;
pub const MIN: f32 = 0.5;
pub const MAX: f32 = 2.5;

pub struct UiZoom {
    value: f32,
    target: f32,
    start: f32,
    elapsed: f32,
    last_tick: Option<f64>,
}

impl Default for UiZoom {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl UiZoom {
    /// Restore directly at the saved scale, without animating on startup.
    pub fn new(value: f32) -> Self {
        let value = if value.is_finite() {
            value.clamp(MIN, MAX)
        } else {
            1.0
        };
        Self {
            value,
            target: value,
            start: value,
            elapsed: 0.0,
            last_tick: None,
        }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn retarget(&mut self, factor: f32) -> bool {
        if !factor.is_finite() || factor <= 0.0 || factor == 1.0 {
            return false;
        }
        // Reversing the wheel should reverse the visible zoom immediately,
        // without first having to unwind the unfinished previous step.
        let base = if (self.target - self.value) * (factor - 1.0) < 0.0 {
            self.value
        } else {
            self.target
        };
        let next = (base * factor).clamp(MIN, MAX);
        if next == self.target {
            return false;
        }
        self.start = self.value;
        self.target = next;
        self.elapsed = 0.0;
        true
    }

    /// Advances at the host's frame rate; returns whether the scale changed.
    pub fn tick(&mut self, now: f64) -> bool {
        if !self.is_animating() {
            self.last_tick = None;
            return false;
        }
        let dt = self
            .last_tick
            .map_or(1.0 / 60.0, |last| (now - last).max(0.0) as f32);
        self.last_tick = Some(now);
        self.elapsed = (self.elapsed + dt).min(DURATION);
        let t = self.elapsed / DURATION;
        let ease = 1.0 - (1.0 - t).powi(3);
        self.value = if t >= 1.0 {
            self.last_tick = None;
            self.target
        } else {
            // Interpolate ratios so zoom-in and zoom-out have the same feel.
            self.start * (self.target / self.start).powf(ease)
        };
        true
    }

    pub fn is_animating(&self) -> bool {
        self.value != self.target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_zoom_is_immediate_and_validated() {
        for (saved, expected) in [(1.35, 1.35), (0.0, 0.5), (4.0, 2.5), (f32::NAN, 1.0)] {
            let mut zoom = UiZoom::new(saved);
            assert_eq!(zoom.value(), expected);
            assert!(!zoom.is_animating());
            assert!(!zoom.tick(0.0));
            zoom.retarget(1.1);
            zoom.tick(1.0);
            assert!(zoom.value() >= expected);
        }
    }

    #[test]
    fn zoom_eases_promptly_and_finishes_without_overshoot() {
        let mut zoom = UiZoom::default();
        assert!(zoom.retarget(1.2));
        assert_eq!(zoom.value(), 1.0);
        zoom.tick(0.0);
        assert!(zoom.value() > 1.05 && zoom.value() < 1.2);
        let mut previous = zoom.value();
        for frame in 1..=20 {
            zoom.tick(frame as f64 / 120.0);
            assert!(zoom.value() >= previous && zoom.value() <= 1.2);
            previous = zoom.value();
        }
        assert_eq!(zoom.value(), 1.2);
        assert!(!zoom.is_animating());
        assert!(!zoom.tick(1.0));
    }

    #[test]
    fn repeated_input_accumulates_but_reversal_responds_at_once() {
        let mut zoom = UiZoom::default();
        zoom.retarget(1.2);
        zoom.retarget(1.2);
        zoom.tick(0.0);
        let before = zoom.value();
        zoom.retarget(1.0 / 1.2);
        zoom.tick(1.0 / 60.0);
        assert!(zoom.value() < before);
        zoom.tick(1.0);
        assert!(!zoom.is_animating());
    }

    #[test]
    fn zoom_limits_and_invalid_input_do_not_keep_frames_running() {
        let mut zoom = UiZoom::default();
        for factor in [f32::NAN, f32::INFINITY, 0.0, -1.0, 1.0] {
            assert!(!zoom.retarget(factor));
        }
        zoom.retarget(100.0);
        zoom.tick(0.0);
        zoom.tick(1.0);
        assert_eq!(zoom.value(), 2.5);
        assert!(!zoom.retarget(1.2));
        zoom.retarget(0.001);
        zoom.tick(2.0);
        zoom.tick(3.0);
        assert_eq!(zoom.value(), 0.5);
    }

    #[test]
    fn a_new_gesture_after_idle_still_eases() {
        let mut zoom = UiZoom::default();
        zoom.retarget(1.2);
        zoom.tick(0.0);
        zoom.tick(1.0);
        zoom.retarget(1.2);
        zoom.tick(10.0);
        assert!(zoom.value() > 1.2 && zoom.value() < 1.44);
    }
}
