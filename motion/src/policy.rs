use std::time::Duration;

use crate::{Curve, Spring, TimingCurve};

/// How much motion the user wants: one choice that every transition in a window goes through.
///
/// Curves are written for [`Standard`](Self::Standard). The other policies change how long a
/// curve takes and never its shape, so a spring keeps its damping and an easing keeps its bezier.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MotionPolicy {
    /// No motion: every value goes to its target at once.
    None,
    /// Transitions take four fifths of their time.
    Snappy,
    /// Transitions play as written.
    #[default]
    Standard,
    /// Transitions take a quarter longer.
    Smooth,
}

impl MotionPolicy {
    /// How long a transition takes compared with the curve it was written with, or `None` when
    /// nothing moves.
    pub const fn time_scale(self) -> Option<f32> {
        match self {
            Self::None => None,
            Self::Snappy => Some(0.8),
            Self::Standard => Some(1.0),
            Self::Smooth => Some(1.25),
        }
    }

    /// Whether anything moves at all.
    pub const fn allows_motion(self) -> bool {
        self.time_scale().is_some()
    }

    /// The curve to play for a change written with `curve`, or `None` when the change must land
    /// at once. A repeating curve keeps its pace: it shows activity and leads nowhere, so there
    /// is no wait to shorten.
    pub fn resolve(self, curve: impl Into<Curve>) -> Option<Curve> {
        let curve = curve.into();
        let scale = self.time_scale()?;
        let plays_as_written = scale == 1.0 || curve.repeats();
        Some(if plays_as_written {
            curve
        } else {
            curve.time_scaled(scale)
        })
    }

    /// The spring to play for a change written with `spring`, or `None` when the change must
    /// land at once. For code that steps a [`Spring`] itself.
    pub fn resolve_spring(self, spring: Spring) -> Option<Spring> {
        self.time_scale().map(|scale| spring.time_scaled(scale))
    }
}

impl Curve {
    /// This curve taking `factor` times as long, with the same shape.
    #[must_use]
    pub fn time_scaled(self, factor: f32) -> Self {
        match self {
            Self::Spring(spring) => Self::Spring(spring.time_scaled(factor)),
            Self::Timing(timing) => Self::Timing(TimingCurve {
                duration: Duration::try_from_secs_f64(
                    timing.duration.as_secs_f64() * f64::from(factor.max(0.0)),
                )
                .unwrap_or(Duration::MAX),
                ..timing
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Animation;

    const MOVING: [MotionPolicy; 3] = [
        MotionPolicy::Snappy,
        MotionPolicy::Standard,
        MotionPolicy::Smooth,
    ];

    fn value_at(curve: Curve, seconds: f32) -> f32 {
        Animation::new(0.0_f32, 100.0, 0.0, Duration::ZERO, curve)
            .sample(Duration::from_secs_f32(seconds))
            .value
    }

    fn settling_millis(curve: Curve) -> u64 {
        let animation = Animation::new(0.0_f32, 100.0, 0.0, Duration::ZERO, curve);
        (0..10_000)
            .find(|millis| animation.sample(Duration::from_millis(*millis)).finished)
            .unwrap_or(u64::MAX)
    }

    #[test]
    fn standard_plays_every_curve_as_written() {
        for curve in [Curve::from(Spring::snappy()), Curve::ease_out(120)] {
            assert_eq!(MotionPolicy::default().resolve(curve), Some(curve));
        }
    }

    #[test]
    fn no_motion_resolves_no_curve_not_even_a_repeating_one() {
        for curve in [
            Curve::from(Spring::bouncy()),
            Curve::ease(200),
            Curve::linear(900).repeating(),
        ] {
            assert_eq!(MotionPolicy::None.resolve(curve), None);
        }
        assert_eq!(MotionPolicy::None.resolve_spring(Spring::smooth()), None);
        assert!(!MotionPolicy::None.allows_motion());
    }

    #[test]
    fn a_policy_stretches_time_and_keeps_the_shape() {
        for policy in MOVING {
            let scale = policy.time_scale().unwrap_or_default();
            for curve in [
                Curve::from(Spring::snappy()),
                Curve::from(Spring::smooth()),
                Curve::from(Spring::bouncy()),
                Curve::ease_in_out(240),
            ] {
                let resolved = policy.resolve(curve).unwrap_or(curve);
                for step in 1..20 {
                    let seconds = step as f32 * 0.02;
                    let (written, played) = (
                        value_at(curve, seconds),
                        value_at(resolved, seconds * scale),
                    );
                    assert!(
                        (written - played).abs() < 0.2,
                        "{policy:?} {curve:?} at {seconds}: {written} != {played}"
                    );
                }
            }
        }
    }

    #[test]
    fn snappy_settles_before_standard_and_smooth_after_it() {
        for curve in [Curve::from(Spring::snappy()), Curve::ease_out(200)] {
            let settled =
                MOVING.map(|policy| settling_millis(policy.resolve(curve).unwrap_or(curve)));
            assert!(settled[0] < settled[1] && settled[1] < settled[2]);
        }
    }

    #[test]
    fn an_indicator_keeps_its_pace_while_motion_is_allowed() {
        let turning = Curve::linear(1000).repeating();
        for policy in MOVING {
            assert_eq!(policy.resolve(turning), Some(turning));
        }
    }
}
