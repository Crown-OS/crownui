/// Accent choices available without the CrownOS configuration service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum AccentColor {
    /// Default CrownUI purple.
    #[default]
    Purple,
    /// Blue.
    Blue,
    /// Green.
    Green,
    /// Orange.
    Orange,
    /// Pink.
    Pink,
}
