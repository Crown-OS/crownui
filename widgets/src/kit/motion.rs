use crownconfig::{AnimationProfile, Appearance, SectionWatch, load_appearance, watch_section};
use motion::MotionPolicy;
use reactive::Signal;
use view::Cx;

/// The motion policy that stands for the user's animation profile.
pub const fn motion_policy(profile: AnimationProfile) -> MotionPolicy {
    match profile {
        AnimationProfile::None => MotionPolicy::None,
        AnimationProfile::Snappy => MotionPolicy::Snappy,
        AnimationProfile::Standard => MotionPolicy::Standard,
        AnimationProfile::Smooth => MotionPolicy::Smooth,
    }
}

/// Makes the window play motion as `profile` says.
pub fn apply_motion_profile(cx: &mut Cx, profile: AnimationProfile) {
    let next = motion_policy(profile);
    let policy = cx.motion_policy();
    if policy.with_untracked(cx, |current| *current != next) {
        policy.set(cx, next);
    }
}

/// Makes the window follow the animation profile of `appearance.ron` while the calling component
/// is mounted. For a window with a theme of its own: `provide_configured_theme` does this too.
pub fn provide_configured_motion(cx: &mut Cx) -> Signal<MotionPolicy> {
    let watch = watch_section(Appearance::SECTION, Appearance::default());
    apply_motion_profile(cx, load_appearance().animations);
    follow_config(cx, watch);
    cx.motion_policy()
}

fn follow_config(cx: &mut Cx, mut watch: SectionWatch<Appearance>) {
    let next_change = async move {
        let appearance = watch.changed().await;
        (watch, appearance.animations)
    };
    cx.spawn(next_change, move |cx, (watch, profile)| {
        apply_motion_profile(cx, profile);
        follow_config(cx, watch);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_profile_plays_motion_as_written() {
        assert_eq!(
            motion_policy(AnimationProfile::default()),
            MotionPolicy::default()
        );
    }
}
