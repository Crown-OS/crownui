/// The environment that owns the window. Processor architecture does not change its controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostPlatform {
    /// An offscreen window with deterministic defaults.
    Headless,
    /// The CrownOS desktop.
    Crown,
    /// Other Linux desktops.
    Linux,
    /// Microsoft Windows.
    Windows,
    /// macOS.
    Mac,
    /// Android.
    Android,
}

impl HostPlatform {
    /// The operating environment of this process. Read the session once, before first paint.
    pub fn current() -> Self {
        if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            static DESKTOP: std::sync::OnceLock<HostPlatform> = std::sync::OnceLock::new();
            *DESKTOP.get_or_init(|| {
                let session = std::env::var("XDG_CURRENT_DESKTOP")
                    .ok()
                    .filter(|session| !session.trim().is_empty())
                    .or_else(|| std::env::var("XDG_SESSION_DESKTOP").ok())
                    .unwrap_or_default();
                Self::desktop(&session)
            })
        }
    }

    fn desktop(session: &str) -> Self {
        if session
            .split(':')
            .any(|name| name.eq_ignore_ascii_case("crownos") || name.eq_ignore_ascii_case("crown"))
        {
            Self::Crown
        } else {
            Self::Linux
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HostPlatform;

    #[test]
    fn desktop_names_match_complete_case_insensitive_entries() {
        for name in ["Crown", "CrownOS", "crownos:GNOME", "KDE:CROWN"] {
            assert_eq!(HostPlatform::desktop(name), HostPlatform::Crown);
        }
        for name in ["", "GNOME", "KDE", "notcrownos"] {
            assert_eq!(HostPlatform::desktop(name), HostPlatform::Linux);
        }
    }
}
