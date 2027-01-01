use input::NamedKey;

use super::metrics::{DEFAULT_STEPS, PAGE_MULTIPLIER, SHIFT_MULTIPLIER};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SliderScale {
    pub(super) min: f32,
    pub(super) max: f32,
    pub(super) step: Option<f32>,
}

impl SliderScale {
    pub(super) const DEFAULT: Self = Self {
        min: 0.0,
        max: 1.0,
        step: None,
    };

    fn span(self) -> f32 {
        (self.max - self.min).abs().max(f32::EPSILON)
    }

    pub(super) fn keyboard_step(self) -> f32 {
        self.step.unwrap_or(self.span() / DEFAULT_STEPS)
    }

    fn lowest(self) -> f32 {
        self.min.min(self.max)
    }

    fn highest(self) -> f32 {
        self.min.max(self.max)
    }

    fn direction(self) -> f32 {
        if self.max < self.min { -1.0 } else { 1.0 }
    }

    pub(super) fn settle(self, value: f32) -> f32 {
        let (low, high) = (self.lowest(), self.highest());
        if value.is_nan() {
            return self.min;
        }
        if value <= low {
            return low;
        }
        if value >= high {
            return high;
        }
        let snapped = match self.step {
            Some(step) if step > 0.0 && step.is_finite() => {
                self.min + ((value - self.min) / step).round() * step
            }
            _ => value,
        };
        snapped.clamp(low, high)
    }

    pub(super) fn progress(self, value: f32) -> f32 {
        if self.max == self.min || value.is_nan() {
            return 0.0;
        }
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    pub(super) fn value_at(self, progress: f32) -> f32 {
        if progress.is_nan() {
            return self.min;
        }
        let progress = progress.clamp(0.0, 1.0);
        if progress <= 0.0 {
            return self.min;
        }
        if progress >= 1.0 {
            return self.max;
        }
        self.settle(self.min + progress * (self.max - self.min))
    }

    pub(super) fn nudged(self, value: f32, steps: f32) -> f32 {
        self.settle(value + steps * self.direction() * self.keyboard_step())
    }

    /// The part of `steps` that moves the value: a stepped scale only moves by whole steps.
    pub(super) fn whole_steps(self, steps: f32) -> f32 {
        match self.step {
            Some(step) if step > 0.0 => steps.trunc(),
            _ => steps,
        }
    }

    pub(super) fn after_key(self, value: f32, key: NamedKey, shift: bool) -> Option<f32> {
        let arrow = if shift { SHIFT_MULTIPLIER } else { 1.0 };
        let next = match key {
            NamedKey::ArrowRight | NamedKey::ArrowUp => self.nudged(value, arrow),
            NamedKey::ArrowLeft | NamedKey::ArrowDown => self.nudged(value, -arrow),
            NamedKey::PageUp => self.nudged(value, PAGE_MULTIPLIER),
            NamedKey::PageDown => self.nudged(value, -PAGE_MULTIPLIER),
            NamedKey::Home => self.min,
            NamedKey::End => self.max,
            _ => return None,
        };
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERCENT: SliderScale = SliderScale {
        min: 0.0,
        max: 100.0,
        step: None,
    };

    #[test]
    fn progress_and_value_are_inverses_inside_the_range() {
        assert_eq!(PERCENT.progress(25.0), 0.25);
        assert_eq!(PERCENT.value_at(0.25), 25.0);
        assert_eq!(PERCENT.progress(-5.0), 0.0);
        assert_eq!(PERCENT.progress(500.0), 1.0);
    }

    #[test]
    fn a_degenerate_range_sits_at_zero_progress() {
        let flat = SliderScale {
            min: 3.0,
            max: 3.0,
            step: None,
        };
        assert_eq!(flat.progress(3.0), 0.0);
        assert_eq!(flat.value_at(0.7), 3.0);
    }

    #[test]
    fn arrows_move_a_hundredth_of_the_range_and_shift_moves_ten_times_that() {
        assert_eq!(
            PERCENT.after_key(50.0, NamedKey::ArrowRight, false),
            Some(51.0)
        );
        assert_eq!(
            PERCENT.after_key(50.0, NamedKey::ArrowDown, false),
            Some(49.0)
        );
        assert_eq!(PERCENT.after_key(50.0, NamedKey::ArrowUp, true), Some(60.0));
    }

    #[test]
    fn home_end_and_pages_jump_and_everything_clamps() {
        assert_eq!(PERCENT.after_key(50.0, NamedKey::Home, false), Some(0.0));
        assert_eq!(PERCENT.after_key(50.0, NamedKey::End, false), Some(100.0));
        assert_eq!(PERCENT.after_key(50.0, NamedKey::PageUp, false), Some(60.0));
        assert_eq!(PERCENT.nudged(99.5, 10.0), 100.0);
        assert_eq!(PERCENT.after_key(50.0, NamedKey::Tab, false), None);
    }

    #[test]
    fn a_step_snaps_pointer_values_and_sets_the_keyboard_increment() {
        let stepped = SliderScale {
            min: 0.0,
            max: 10.0,
            step: Some(2.0),
        };
        assert_eq!(stepped.value_at(0.33), 4.0);
        assert_eq!(
            stepped.after_key(4.0, NamedKey::ArrowRight, false),
            Some(6.0)
        );
        assert_eq!(stepped.after_key(4.0, NamedKey::PageUp, false), Some(10.0));
    }

    #[test]
    fn endpoints_are_reachable_when_range_is_not_divisible_by_step() {
        let scale = SliderScale {
            min: 0.0,
            max: 10.0,
            step: Some(3.0),
        };
        assert_eq!(
            scale.value_at(0.0),
            scale.after_key(5.0, NamedKey::Home, false).unwrap_or(-1.0)
        );
        assert_eq!(
            scale.value_at(1.0),
            scale.after_key(0.0, NamedKey::End, false).unwrap_or(-1.0)
        );
        assert_eq!(scale.value_at(0.95), 9.0);
        assert_eq!(
            scale.after_key(9.0, NamedKey::ArrowRight, false),
            Some(10.0)
        );

        let larger_step = SliderScale {
            min: 0.0,
            max: 1.0,
            step: Some(3.0),
        };
        assert_eq!(larger_step.value_at(0.0), 0.0);
        assert_eq!(larger_step.value_at(1.0), 1.0);
        assert_eq!(
            larger_step.after_key(0.0, NamedKey::ArrowRight, false),
            Some(1.0)
        );
        assert_eq!(
            larger_step.after_key(1.0, NamedKey::ArrowLeft, false),
            Some(0.0)
        );
    }

    #[test]
    fn fractional_steps_nonzero_minimum_and_reversed_bounds_work_consistently() {
        let fractional = SliderScale {
            min: 0.5,
            max: 1.85,
            step: Some(0.4),
        };
        assert_eq!(fractional.value_at(0.0), 0.5);
        assert_eq!(fractional.value_at(1.0), 1.85);
        assert!((fractional.value_at(0.3) - 0.9).abs() < 1e-5);
        assert_eq!(
            fractional.after_key(1.7, NamedKey::ArrowRight, false),
            Some(1.85)
        );

        let offset_fractional = SliderScale {
            min: 100.0,
            max: 100.7,
            step: Some(0.3),
        };
        assert_eq!(offset_fractional.value_at(0.0), 100.0);
        assert_eq!(offset_fractional.value_at(1.0), 100.7);

        let reversed = SliderScale {
            min: 10.0,
            max: 0.0,
            step: Some(3.0),
        };
        assert_eq!(reversed.value_at(0.0), 10.0);
        assert_eq!(reversed.value_at(1.0), 0.0);
        assert_eq!(reversed.value_at(0.3), 7.0);
        assert_eq!(
            reversed.after_key(10.0, NamedKey::ArrowRight, false),
            Some(7.0)
        );
        assert_eq!(
            reversed.after_key(1.0, NamedKey::ArrowRight, false),
            Some(0.0)
        );
        assert_eq!(
            reversed.after_key(4.0, NamedKey::ArrowLeft, false),
            Some(7.0)
        );
        assert_eq!(reversed.after_key(0.0, NamedKey::Home, false), Some(10.0));
        assert_eq!(reversed.after_key(10.0, NamedKey::End, false), Some(0.0));
    }
}
