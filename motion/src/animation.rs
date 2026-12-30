use std::time::Duration;

use crate::{Animatable, Curve};

/// One animation segment of a property.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Animation<T: Animatable> {
    from: T,
    to: T,
    initial_velocity: T,
    start: Duration,
    curve: Curve,
}

/// A sampled animation state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample<T> {
    /// Current value.
    pub value: T,
    /// Current velocity per second.
    pub velocity: T,
    /// Whether the animation reached its target and stopped moving.
    pub finished: bool,
}

impl<T: Animatable> Animation<T> {
    /// Animates from `from` to `to` starting at `start`, already moving at `initial_velocity`.
    pub fn new(from: T, to: T, initial_velocity: T, start: Duration, curve: Curve) -> Self {
        Self {
            from,
            to,
            initial_velocity,
            start,
            curve,
        }
    }

    /// The value this animation ends at.
    pub fn target(&self) -> T {
        self.to
    }

    /// Checks whether the selected components have equal endpoints and zero initial velocity.
    ///
    /// Use a linear projection such as `|point| point.x` or a tuple of fields. Only then
    /// does a positive result imply that those components stay constant. For example,
    /// `f32::abs` hides the change from -1 to 1 even though the value passes through zero.
    pub fn holds<P: PartialEq>(&self, part: impl Fn(T) -> P) -> bool {
        let rest = self.to.sub(self.to);
        part(self.from) == part(self.to) && part(self.initial_velocity) == part(rest)
    }

    /// The state at `now`.
    pub fn sample(&self, now: Duration) -> Sample<T> {
        let elapsed = now.saturating_sub(self.start).as_secs_f32();
        match self.curve {
            Curve::Spring(spring) => {
                let offset = self.from.sub(self.to);
                let coefficients = spring.coefficients(elapsed);
                let displacement = offset.scale(coefficients.position_from_offset).add(
                    self.initial_velocity
                        .scale(coefficients.position_from_velocity),
                );
                let velocity = offset.scale(coefficients.velocity_from_offset).add(
                    self.initial_velocity
                        .scale(coefficients.velocity_from_velocity),
                );
                let swing = velocity.scale(spring.offset_per_velocity());
                let finished = T::is_settled(displacement, swing);
                Sample {
                    value: if finished {
                        self.to
                    } else {
                        self.to.add(displacement)
                    },
                    velocity: if finished {
                        self.to.sub(self.to)
                    } else {
                        velocity
                    },
                    finished,
                }
            }
            Curve::Timing(timing) => {
                let duration = timing.duration.as_secs_f32().max(1e-6);
                let cycles = elapsed / duration;
                let progress = if timing.repeats {
                    cycles.fract()
                } else {
                    cycles.min(1.0)
                };
                let finished = !timing.repeats && progress >= 1.0;
                let span = self.to.sub(self.from);
                Sample {
                    value: self.from.add(span.scale(timing.easing.ease(progress))),
                    velocity: if finished {
                        span.scale(0.0)
                    } else {
                        span.scale(timing.easing.slope(progress) / duration)
                    },
                    finished,
                }
            }
        }
    }

    /// A new segment toward `to` that starts from this one's value and velocity at `now`.
    pub fn retarget(&self, now: Duration, to: T, curve: Curve) -> Self {
        let current = self.sample(now);
        Self::new(current.value, to, current.velocity, now, curve)
    }
}

#[cfg(test)]
mod tests {
    use geometry::{BLACK, Point, Rect, Size, TRANSPARENT, WHITE};

    use super::*;
    use crate::{PIXEL_SETTLE_DISPLACEMENT, Spring};

    #[test]
    fn springs_reach_the_target_exactly_once_settled() {
        let animation =
            Animation::new(0.0_f32, 100.0, 0.0, Duration::ZERO, Spring::smooth().into());
        let sample = animation.sample(Duration::from_secs(3));
        assert!(sample.finished);
        assert_eq!(sample.value, 100.0);
    }

    #[test]
    fn a_rect_snaps_to_its_target_within_half_a_pixel() {
        let to = Rect::new(Point::ZERO, Size::new(260.0, 32.0));
        let animation = Animation::new(
            Rect::new(Point::ZERO, Size::new(160.0, 32.0)),
            to,
            Rect::new(Point::ZERO, Size::ZERO),
            Duration::ZERO,
            Spring::snappy().into(),
        );
        let early = animation.sample(Duration::from_millis(100));
        assert!(!early.finished);
        let mut finished_at = None;
        for millis in (0..2000).step_by(8) {
            if animation.sample(Duration::from_millis(millis)).finished {
                finished_at = Some(millis);
                break;
            }
        }
        let finished_at = finished_at.expect("the spring never settled");
        assert!(finished_at < 900, "settled after {finished_at} ms");
        assert_eq!(
            animation.sample(Duration::from_millis(finished_at)).value,
            to
        );
    }

    #[test]
    fn unitless_values_keep_a_fine_tolerance() {
        let animation = Animation::new(0.0_f32, 1.0, 0.0, Duration::ZERO, Spring::smooth().into());
        let mut finished_at = Duration::ZERO;
        while !animation.sample(finished_at).finished {
            finished_at += Duration::from_millis(4);
        }
        let before = animation.sample(finished_at - Duration::from_millis(4));
        assert!((before.value - 1.0).abs() < 0.01, "{before:?}");
    }

    /// A spring that settles early must not have shown anything afterwards, whatever its preset,
    /// distance, starting speed and refresh rate.
    #[test]
    fn nothing_visible_is_left_when_a_spring_settles() {
        let origin = Rect::new(Point::ZERO, Size::ZERO);
        let at_x = |x| Rect::new(Point::new(x, 0.0), Size::ZERO);
        let rest_of = |spring: Spring, distance: f32, speed: f32| {
            let animation = Animation::new(
                at_x(distance),
                origin,
                at_x(speed),
                Duration::ZERO,
                spring.into(),
            );
            let settled_at = (0..5000)
                .map(Duration::from_millis)
                .find(|now| animation.sample(*now).finished)
                .expect("the spring settles");
            (0..2000)
                .map(|millis| {
                    let seconds = (settled_at + Duration::from_millis(millis)).as_secs_f32();
                    let after = spring.coefficients(seconds);
                    let offset = distance * after.position_from_offset
                        + speed * after.position_from_velocity;
                    offset.abs()
                })
                .fold(0.0, f32::max)
        };
        for spring in [
            Spring::snappy(),
            Spring::smooth(),
            Spring::crisp(),
            Spring::bouncy(),
            Spring::interactive(),
            Spring::new(0.4, 0.2),
            Spring::new(0.4, 3.0),
        ] {
            for distance in [0.0, 0.4, 1.0, 10.0, 100.0, 1000.0] {
                for speed in [-2000.0, -50.0, 0.0, 6.0, 900.0] {
                    let rest = rest_of(spring, distance, speed);
                    assert!(
                        rest < PIXEL_SETTLE_DISPLACEMENT,
                        "{rest} px left of {distance} px at {speed} px/s with {spring:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_fade_stops_soon_after_its_last_visible_step() {
        let one_step = 1.0 / 255.0;
        for (spring, slowest) in [
            (Spring::crisp(), 230),
            (Spring::snappy(), 340),
            (Spring::smooth(), 600),
        ] {
            let fade = Animation::new(BLACK, WHITE, TRANSPARENT, Duration::ZERO, spring.into());
            let frames = (0..5000).map(Duration::from_millis);
            let settled = frames.clone().find(|now| fade.sample(*now).finished);
            let settled = settled.expect("the fade settles");
            assert!(settled < Duration::from_millis(slowest), "{settled:?}");
            let last = fade.sample(settled - Duration::from_millis(1));
            assert!((last.value.r - 1.0).abs() < 2.0 * one_step, "{last:?}");
        }
    }

    #[test]
    fn retargeting_keeps_position_and_velocity_continuous() {
        let first = Animation::new(
            Point::ZERO,
            Point::new(100.0, 0.0),
            Point::ZERO,
            Duration::ZERO,
            Spring::snappy().into(),
        );
        let switch_at = Duration::from_millis(80);
        let before = first.sample(switch_at);
        let second = first.retarget(switch_at, Point::new(0.0, 100.0), Spring::snappy().into());
        let after = second.sample(switch_at);
        assert_eq!(before.value, after.value);
        assert_eq!(before.velocity, after.velocity);
    }

    #[test]
    fn a_part_holds_only_when_it_neither_changes_nor_swings() {
        let at = |x, y| Point::new(x, y);
        let slide = |to, velocity| {
            Animation::new(
                at(5.0, 5.0),
                to,
                velocity,
                Duration::ZERO,
                Spring::snappy().into(),
            )
        };
        let still = slide(at(9.0, 5.0), Point::ZERO);
        assert!(!still.holds(|point| point.x) && still.holds(|point| point.y));
        let swinging = slide(at(9.0, 5.0), at(0.0, 40.0));
        assert!(!swinging.holds(|point| point.y));
    }

    #[test]
    fn repeating_timing_curves_loop_and_never_finish() {
        let animation = Animation::new(
            0.0_f32,
            360.0,
            0.0,
            Duration::ZERO,
            Curve::linear(1000).repeating(),
        );
        assert!((animation.sample(Duration::from_millis(250)).value - 90.0).abs() < 1e-3);
        let second_turn = animation.sample(Duration::from_millis(1250));
        assert!((second_turn.value - 90.0).abs() < 1e-2);
        assert!(!animation.sample(Duration::from_secs(3600)).finished);
    }

    #[test]
    fn timing_curves_finish_at_their_duration() {
        let animation =
            Animation::new(10.0_f32, 20.0, 0.0, Duration::ZERO, Curve::ease_in_out(200));
        assert!(!animation.sample(Duration::from_millis(199)).finished);
        let done = animation.sample(Duration::from_millis(200));
        assert!(done.finished);
        assert_eq!(done.value, 20.0);
    }
}
