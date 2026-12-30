# widgets

The primitive building blocks every CrownUI app and every `kit` widget is made of. Each is a
`view::Kind` plus a lowercase builder function returning `Element<…>`, so every Tailwind modifier,
DOM listener and variant applies.

| Function | Kind | Notes |
|---|---|---|
| `text(content)` | `TextKind` | content may be a literal, `Signal<String>`, `Memo` or `bind(..)` |
| `vstack(children)` / `hstack(..)` / `zstack(..)` | `StackKind` | flex column / row; zstack overlays children |
| `spacer()` | `SpacerKind` | grows to fill |
| `divider()` | `DividerKind` | 1px separator |
| `button(label)` | `ButtonKind` | role button, focusable, Enter/Space click |
| `toggle(on)` | `ToggleKind` | switch bound to a `Signal<bool>`, animated knob |
| `text_field(value)` | `TextFieldKind` | editable `Signal<String>`; fires `on_input`/`on_change`/`on_submit` |
| `text_area(value, placeholder)` | `TextAreaKind` | Edit multiple lines. Enter adds a line and Ctrl+Enter submits. |
| `scroll_view(content)` | `ScrollViewKind` | wheel/touchpad scrolling with clamped offset; `.scroll_handle(handle)` (`ScrollOptions`) lets app code read and drive it |
| `lazy_vstack(items, key, row_height, row)` | `LazyVStackKind` | virtualized list: only visible rows are mounted |
| `lazy_list(count, revision, row_height, row)` | `LazyListKind` | virtualized list addressed by index: `row(cx, index)` reads app data, nothing is cloned; bumping `revision` rebuilds the rows in view; `.content_padding(px)` (`LazyListOptions`), `.scroll_handle(handle)` |
| `lazy_grid(count, revision, cell, gap, item)` | `LazyListKind` | the same as an auto-fill grid (`repeat(auto-fill, minmax(cell.width, 1fr))`); whole rows in view plus 4 of overscan are mounted; `ScrollHandle::columns` reports the column count |
| `variable_list(items, key, estimated_height, row)` | `VariableListKind` | virtualized list of rows as tall as their content; the top visible row stays put across prepends, height changes and resizes; `.scroll_handle(handle)` drives the offset (the handle's index methods do nothing here) |
| `canvas(painter)` | `CanvasKind` | custom drawing into a `DrawList`, re-run on size/signal change |
| `image(width, height, rgba)` | `ImageKind` | straight-alpha RGBA8 pixels, freed on unmount |
| `cover_image(image, natural_size, radius)` | `CoverImageKind` | a registered image cropped to cover its box, rounded |
| `svg(source)` / `icon(source, tint)` | `SvgKind` | vector art via usvg (solid fills/strokes) |
| `popover(anchor, open, content)` | `PopoverKind` | overlay below the anchor; Escape closes |

## Adaptive controls

`kit::ControlStyle::Automatic` is the default. It selects Crown, Linux, Windows, Mac or
Material from the window host. The processor architecture does not affect presentation.
`crowntest::TestApp` uses a deterministic headless host with Crown geometry. Set
`cx.provide(windowing::HostPlatform::Android)` inside a test component to simulate another host.

- `kit::provide_control_style(cx, style)` returns a signal. Set it to change the mounted controls
  in that scope. A nested scope can supply its own style. Explicit dimensions take precedence.
- `kit::use_control_style(cx)` returns a `ControlContext`. Read `context.metrics(runtime)` inside
  a binding or a painter. To extend a profile, copy `ControlStyle::Mac.metrics(context.host)`,
  edit its fields, then provide `ControlStyle::Custom(metrics)`. Use positive dimensions and
  leave room for the switch thumb inside its track.
- `kit::window_header(title)` provides a heading and the Linux client window controls.
  Changing a visual style never changes frame ownership or keyboard shortcuts.
- `kit::navigation_split(show_detail, menu, detail)` uses one page below 600 logical pixels,
  a compact sidebar from 600 to 839, and a full sidebar from 840. Set the Boolean signal on
  selection and clear it on Back. Both views stay mounted.
- `kit::select` opens a bottom sheet in compact touch windows and an anchored list elsewhere.
  Use `.presentation(SelectPresentation::Anchored)` or `.presentation(SelectPresentation::Sheet)`
  to override this choice. Resize keeps focus, the highlight and the committed selection.
- `kit::setting_row` stacks the label above the editor when the row is narrower than 356 logical pixels.
  Buttons, switches, text inputs, search and sliders use the common metrics. Other kit components
  inherit the palette. Canvas and explicitly styled layout primitives keep their own geometry.

Run `cargo run -p crownui --example preferences` for the shared screen. The preview catalog
contains the window header and navigation split. See `tests/kit_adaptive.rs` for examples of
style overrides, resizing and input tests.

## Themed widgets

Ported from `crownuikit` with its geometry, springs and palette. Every color comes from one `Theme`
read through `use_theme(cx)`; `provide_theme(cx, theme)` sets it for a subtree and
on Linux, `provide_configured_theme(cx)` builds it from `appearance.ron` (mode, accent) and `theme.ron`
(accent gradient and per-slot overrides) via `crownconfig`, following edits while mounted. It also applies the
animation profile to the window (`cx.motion_policy()`); a window with its own theme calls
`provide_configured_motion(cx)`.

- Options are chained on the element before listeners: `button("Save").variant(ButtonVariant::Primary)`.
- Register the bundled font: `AppConfig::new(..).font(kit::inter_font().to_vec(), Some(kit::INTER_FAMILY))`.
- Shell building blocks: `quick_panel(rows)` with `panel_header` (`.switch(on)`), `panel_slider`, `panel_section`
  (`.disclosure()`), `panel_item` (`.badge`/`.glyph`/`.detail`/`.trailing`/`.selected`/`.chevron`/`.inert`),
  `panel_action`, `panel_readout`, `panel_separator` — the control-centre panels a status bar opens; and
  `calendar(today)`, a six-week month grid that pages itself (`CalendarDate` carries its own date math).
- File-manager pieces: `path_bar(segments, on_select)` (breadcrumb of `PathSegment`s, folds leading
  segments into an ellipsis when short of room, `.on_segment_drag_over`/`.on_segment_drop` per segment),
  `tag_chip(label, dot)` (22px tag pill), and `sidebar_item(..)` `.trailing_text(caption)` /
  `.trailing(view)` for counts, status dots and eject buttons.
- Overlays: `tooltip(label, content)`, `toast_host(content)` + `use_toasts(cx).show(cx, msg)` (`Toast`,
  auto-dismissed bottom-center), `dialog(open, content)` (scrim, focus trap, Escape) and
  `context_menu_at(position, items)` (pointer-anchored, flips at window edges); they cover the window
  through `util::window_cover`.
- Recorder pieces: `level_meter(peak)` (`.rms(level)`, `.vertical()`; 60 dB scale, warning/danger near
  clipping, a peak hold clocked by its updates), `live_waveform(history)` (scrolls a fixed-capacity
  `LevelHistory` the app pushes into) and `waveform(peaks, progress)` (a saved take's `WaveformPeaks` fitted
  to the width with a playhead; `.on_seeking(|cx, position| ..)` makes it a seek bar).
- Microphone (feature `audio`): `use_microphone(cx, options)` opens an `audio::MicrophoneStream` owned by the
  component and returns `MicrophoneSignals` (`level`, `state` signals). It is fed by the `follow_config`-style
  re-arming `cx.spawn` and stops on unmount. `.take_frames(cx)` hands the frame ring to a worker once.
- Camera (feature `video`): `use_camera(cx, options)` opens a `camera::CameraStream` owned by the component,
  streams its frames into a live image (`cx.image_stream`) and returns `CameraSignals` (`state` signal,
  `image`, `.frame_size(rt)`, `.tap(cx, capacity)` for recorders and photos). `camera_preview(camera)` draws
  it cropped to cover its box and mirrored (`.unmirrored()`, `.radius(r)`); frames redraw only the preview,
  on the render thread.
- `kit::previews()` lists one `Preview` per widget for `cargo xtask preview` and `crowndev`.
