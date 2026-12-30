#![doc = include_str!("../README.md")]
#![deny(missing_docs)]

#[cfg(all(
    feature = "impeller",
    any(feature = "native", all(feature = "wayland", target_os = "linux"))
))]
mod run;
/// Shell apps with surfaces on some or all monitors, kept in step as monitors come and go.
#[cfg(all(feature = "wayland", feature = "impeller", target_os = "linux"))]
pub mod surfaces;

#[cfg(all(feature = "native", feature = "impeller", target_os = "android"))]
pub use run::{AndroidApp, run_android};
#[cfg(all(
    feature = "impeller",
    not(target_os = "android"),
    any(feature = "native", all(feature = "wayland", target_os = "linux"))
))]
pub use run::{run, run_windows};
pub use runtime::{AppConfig, FramePacing, RunError};
#[cfg(all(feature = "wayland", feature = "impeller", target_os = "linux"))]
pub use surfaces::{Surfaces, run_surfaces};
pub use widgets::kit;

/// Everything an app author needs, in one import.
pub mod prelude {
    pub use geometry::{
        BLACK, Color, CornerRadii, CornerShape, Point, Rect, Size, TRANSPARENT, Vector, WHITE, rgb,
        rgba,
    };
    pub use layouting::GridTrack;
    pub use motion::{Curve, MotionPolicy, Spring};
    pub use reactive::{Memo, Runtime, Signal, Store};
    pub use runtime::{AppConfig, FramePacing};
    pub use semantics::Role;
    pub use view::{
        AnyView, ColorScheme, Cx, Element, Event, IntoProp, Listeners, PointerEvents, ScrollHandle,
        Semantic, Shadow, Styled, View, ViewSeq, bind, component, error_boundary, for_each, keyed,
        show,
    };
    pub use widgets::{
        LazyListOptions, ScrollOptions, TextAreaHandle, button, canvas, cover_image, divider,
        hstack, icon, image, lazy_grid, lazy_list, lazy_vstack, popover, scroll_view, spacer, svg,
        text, text_area, text_field, toggle, variable_list, vstack, zstack,
    };
    pub use windowing::{
        Anchor, AppWindows, Capabilities, ClipboardData, CursorIcon, Decorations, DndAction,
        DndActions, DragIcon, DragOutcome, DragSource, HostPlatform, KeyboardInteractivity, Layer,
        LayerExtent, LayerMargin, LayerOptions, Material, MaterialBlur, MaterialShadow,
    };
}

/// Extension points for component libraries and alternative backends.
pub mod ext {
    pub use geometry::Transform;
    pub use graphics::{
        Brush, CreateRenderer, DrawCommand, DrawList, GradientStop, GraphicsBackend, ImageId,
        Paint, Path, PathCommand, Renderer, Stroke, StrokeCap, StrokeJoin, TextHit, TextLayout,
        TextStyle, TextSystem,
    };
    pub use input::{
        AxisSource, Key, Keybind, KeyboardEvent, Modifiers, NamedKey, PointerButton, PointerEvent,
        WheelDelta, WheelEvent,
    };
    pub use layouting::LayoutEngine;
    pub use motion::{Animation, Sample};
    pub use runtime::{InlineApp, Runner};
    pub use view::{
        AppIconRequest, AppTool, ClickEvent, DragEvent, DragLeaveEvent, DragOverEvent, DropEvent,
        FocusEvent, InputEvent, ItemLayout, Kind, LazyIndexKind, Listener, ListenerKind, Modifier,
        NodeId, Prop, StyleProp, ToolInfo, Ui, Variant, VariantStyle, lazy_index,
    };
    pub use windowing::{
        AppIconPlacement, AppWindows, ApplicationHandler, ClipboardReadId, DropAcceptance,
        Platform, PlatformSurface, WindowEvent,
    };
}
