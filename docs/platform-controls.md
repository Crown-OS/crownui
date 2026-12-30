# Adaptive controls

[Implementation plan](platform-plan.md) · [Native ports](platform-ports.md) · [Verification](platform-validation.md)

**PROPOSED · P3 and P8.** An application describes the action, data and hierarchy. CrownUI chooses the control's appearance, placement, input behavior and presentation for the current window. Use [SwiftUI's automatic style selection](https://developer.apple.com/documentation/swiftui/pickerstyle/automatic) as the model. The user's task and data stay the same when the presentation changes.

## Authoring interface

- Keep `crownui::prelude::*`, `crownui::kit`, signals, typed builders, option traits, style modifiers and DOM event names. No platform imports, preprocessor branches or macros in app views.
- Make `Automatic` the default for qualified builds. Let the nearest proposed `kit::provide_control_style(cx, ControlStyle::Crown)` select fixed Crown styling. Add `Automatic`, `Crown`, `Linux`, `Windows`, `Mac` and `Material` to the proposed style enum for scoped overrides and previews. A preview changes presentation only. It cannot create an OS capability.
- Preserve `kit::provide_theme` as a scoped palette override and `provide_configured_theme` as the CrownOS preference source. Keep `ButtonVariant`, `ButtonSize` and explicit styles. Add typed options for intent only where needed, such as a default, cancel or destructive command, a switch or checkbox, and automatic or anchored selection.
- Provide `kit::window_header` for decoration ownership, `kit::navigation_split` for a selection plus detail view, and a command model shared by toolbar, in-window menus, OS menus and keyboard shortcuts. Keep existing `sidebar`, `select` and `dialog` calls usable. A dialog with arbitrary Rust content stays in CrownUI. Offer separate standard alert and file picker requests that the host can own.
- Keep raw drawing and explicitly styled primitives predictable. Apply platform typography, focus, hit targets, editing and default geometry to the unstyled prelude controls too. Do not apply kit chrome to canvas content or change explicit dimensions to mimic another OS.

## How defaults resolve

1. **Read the host.** Put platform facts in `windowing`. Use the existing [capabilities](../windowing/src/platform.rs) for supported operations. Add a per-window snapshot for appearance, accent, contrast, motion, transparency, locale, direction, system fonts, text scale, safe areas, keyboard insets, input capabilities and active input. Use logical viewport size and host density separately.
2. **Seed before mount.** Add a constructor alongside [`Ui::new`](../view/src/ui.rs) that accepts initial facts. Set them in [`Cx`](../view/src/cx.rs) before `root.build`. Read a provisional host profile at startup. A headless test supplies its own. Set the actual size, scale and insets on attach before the first layout. Bind measurements that can change. Never choose a permanent layout from an initial zero size.
3. **Update reactively.** Use the existing `Cx::provide` and `environment` pattern. Keep `color_scheme`, `scale_factor` and `platform_capabilities` as the existing sources of truth. Split new signals by what they invalidate. Give a color change paint work only. Give a font, density or width change measure and layout work where necessary. A pointer move must not invalidate every control.
4. **Resolve one control at a time.** Keep the platform defaults in a new `widgets/src/kit/style/` module. Feed it the control intent, container context, window facts and interaction state. Return metrics, typography, palette slots, animation, feedback, shortcuts and presentation. Let [`use_theme`](../widgets/src/kit/theme/environment.rs) supply all kit colors. Move fixed colors there, including the toggle rim.
5. **Apply precedence.** Start with host defaults, then container context, then nearest scoped overrides, then explicit widget options and modifiers. Enforce accessible focus, safe areas, minimum interactive bounds, forced colors and reduced motion across all styles. Expand hit areas without overlapping neighbors. Do not remap a keyboard shortcut when only the visual style changes.

Keep OS calls out of widget mount and paint functions. Use the current module per control. Share state and commands across its visual variants. Do not create a second widget tree for each OS.

### Host and style selection

On Windows, macOS and Android the active host supplies the initial profile. On Wayland, establish CrownOS from the desktop session or the [Crown protocol bindings](../windowing/src/wayland/protocols/mod.rs) at startup. Otherwise choose the general Linux profile. A change in blur support should affect only the material. It must not switch the entire style. A Crown style requested on another host uses its built-in palette without accessing CrownOS files.

Keep the current `AppConfig::color_scheme` value as the initial scheme. On adaptive hosts, apply the live system preference before first paint when available. Provide a separate explicit fixed-scheme override so a caller can distinguish a deliberate light theme from the current default. Keep the kit theme signal and `.dark(...)` variants in sync. Apply this per window, including when two windows use different overrides.

## Expected behavior

**PROPOSED defaults.** Use system values when available. Use the Crown palette and metrics for CrownOS. On a general Linux desktop, follow [portal appearance settings](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html) and use a conservative desktop style when a preference is absent. Keep Linux behavior explicit where desktops differ.

| Intent | CrownOS and other Linux desktops | Windows | macOS | Android |
|---|---|---|---|---|
| Action | Crown pill or desktop button with visible keyboard focus | Fluent-style button, default emphasis and access keys | Toolbar or push button, Return for the default command when appropriate | Material-style filled or text button, touch feedback |
| Immediate on/off | Labeled switch, full row when it has one action | [Toggle switch](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/toggles) and Space | Switch in settings, checkbox for a form option | Switch with a tappable row and one checked state |
| Pick one value | Anchored list, type-ahead and arrows | Combo box, arrows, Enter and Escape | Pop-up button and menu, segments for a short explicit group | Compact sheet or dialog, anchored list with room and a pointer |
| Edit text | Desktop selection, Ctrl shortcuts, Linux IME | Standard selection, Ctrl shortcuts and IME candidates | System text conventions, Command shortcuts, Option word navigation | Soft keyboard by field purpose, selection handles, IME actions and insets |
| Navigate | Sidebar and detail, collapse when narrow | Navigation pane, compact rail or overlay | Source list, split view, toolbar and menu commands | Single page with Back when narrow, navigation rail or two panes when wide |
| Confirm or dismiss | Centered modal with focus containment | Dialog with default and cancel actions | Window-attached sheet or standard alert | Dialog, bottom sheet or full page, predictive Back where available |
| Secondary action | Right-click, menu key and tooltips | Context menu, Shift+F10 and keyboard hints | Secondary click or Control-click, app menu equivalents | Long press and overflow, secondary mouse button when connected |
| Scroll | Wheel steps, touchpad deltas and kinetic touch | Precision touchpad, wheel settings and keyboard scrolling | Momentum phases and overlay scrollbar preference | Fling, edge feedback and nested scroll handoff |
| Frame | Client header with functional controls or negotiated system frame | System caption, Snap and system menu | Native window buttons and toolbar inset | App bar, system bars, cutouts and IME avoidance |

### Layout, input and state

- Derive layout from available content width, height, font measurements and safe areas. Use Android's [window size classes](https://developer.android.com/develop/ui/views/layout/use-window-size-classes) as starting points. Below 600 dp, show one pane. At 600–839 dp prefer a rail. At 840 dp and above show two panes if both fit. Respect compact height and a hinge. Use measured pane minima on desktop. A large display can still contain a narrow window.
- Use an OS font descriptor and semantic type scale for body, label, heading and caption. Resolve [Windows typography](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography), the macOS system font, Android system fonts and the desktop preference locally. Keep Inter for CrownOS and a bundled fallback. Resolve font fallback and emoji on each platform. Honor Android scaled text, including nonlinear scaling, separately from density.
- Use at least [48 × 48 dp touch targets on Android](https://developer.android.com/guide/topics/ui/accessibility/apps). Reserve large touch targets on hybrid devices even after a mouse moves. Show hover only for a hovering device. Track pointer IDs, cancel interrupted gestures and apply inertia once. Keep Tab focus visible without a permanent mouse focus ring.
- Store navigation selection, draft, editor selection, scroll anchor and popup highlight above the changing presentation. Leave the owner node and its key in place. CrownUI [derives semantic IDs from ancestry](../view/src/cx.rs), so reparenting a keyed node alone cannot guarantee stable identity. Change layout or decoration children first. If reparenting is necessary, transfer focus by stable data identity and publish the new semantic subtree once.
- On a narrow-to-wide transition with a sheet open, preserve the highlighted option, switch to an anchored list and keep the committed selection unchanged. On Escape or Back, return focus to the trigger. If the trigger disappeared, choose the nearest valid focus target. Never emit a change event merely because the layout changed.
- Handle commands through one enabled-state check and one action handler. A row and its switch share a single activation. Suppress duplicate synthetic clicks, key text after IME commit and OS menu accelerators already handled by the host. Keep pointer, keyboard, assistive and test actions equivalent.
- Match the [semantic role](../semantics/src/node.rs) to the actual interaction. A switch and a checkbox can bind the same Boolean but must announce the correct role and checked state. Keep a single labeled trigger for a picker. Expose expanded state and selected items while it is open. Remove hidden presentation variants from hit testing, focus order and the accessibility tree.

## Control migration

**VERIFIED.** [The kit toggle](../widgets/src/kit/toggle/kind.rs) owns a click listener, a checked binding and fixed track geometry. [Select](../widgets/src/kit/select/kind.rs) couples a combo box to an anchored popup. [Text input](../widgets/src/kit/text_input/kind.rs) creates selection state during mount. [The primitive editor](../widgets/src/text_field.rs) and [kit editor](../widgets/src/kit/text_input/editor.rs) both accept Control or Meta for commands. These are the first places to separate intent from appearance.

**PROPOSED.** Work through each group. Reuse [the widget catalog](../widgets/src/kit/previews/mod.rs). Add a preview for each new state, a `widgets/tests/kit_<name>.rs` behavior test, a role and action test, and a native check before closing a group.

| Order | Group | Implementation and acceptance |
|---|---|---|
| 1 | Button, icon, toggle, text input, select, setting row, section, title bar | Convert geometry constants to defaults. Keep signal and event ownership stable. Change select presentation without replacing its trigger. Verify the shared Preferences screen. |
| 2 | Radio and choice lists, toggle groups, slider, segmented bar, calendar, keybind input | Share keyboard and touch behavior. Respect local date format, first weekday, right-to-left layout, focus and value announcements. Keep Crown keybind serialization in its adapter. |
| 3 | Search, suggestions, popup and context menus, popovers, tooltip, dialog, toast, alerts and file picker | Manage placement, nested dismissal, default actions and focus return. Use OS-owned menus and pickers where the host supports them. Keep custom content in an accessible overlay. |
| 4 | Scroll view, lazy lists and grids, sidebar, navigation, path bar, wizard, steps, swipe and transitions | Preserve row keys and scroll position. Test compact height, keyboard reachability, direction changes and interrupted transitions. Disable conflicting edge swipes. |
| 5 | Cards, panes, divider, feedback, status, badge, chips, callout, progress, spinner, shadow, glass, meters and waveform | Apply contrast, type, spacing and motion rules. Replace unavailable translucent effects with an opaque surface. Stop hidden animations. |
| 6 | Quick panel, launcher or layer actions, camera and microphone helpers | Keep shell-only actions conditional. Reuse ordinary rows, meters and image views. Show unavailable capture controls as disabled with a reason or omit them when the feature is absent. |

Compare [kit exports](../widgets/src/kit/mod.rs) and [primitive exports](../widgets/src/lib.rs) with the preview inventory at release. Classify every new export. Layout primitives, SVG, canvas and image drawing must preserve authored geometry.

### Acceptance example

In Preferences, type a combining character in Name, turn Sync on, open Layout and highlight Detailed. Resize, rotate or change text scale with the picker open. Cancel once, reopen, and commit Detailed. The first dismissal leaves the old value. The second updates it once. The draft, selection and focus survive. A screen reader announces the label, current value and available action once. Repeat with the OS appearance changed and with two windows using different scoped styles.
