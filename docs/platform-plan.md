# Adaptive CrownUI on desktop and Android

**PROPOSED · Implementation plan · 29 December 2026**

See [implementation status](platform-status.md) for the branch, test commands and remaining work. The audit below describes the starting revision.

Build a settings screen once in Rust. On a phone, the user opens a page, taps a row and picks a value in a sheet. On a Mac, the user selects the same setting in a sidebar and uses a pop-up button. On Windows, a keyboard user can reach a combo box with Tab. CrownOS keeps its existing controls. All four actions update the same signal.

Keep CrownUI's retained views, Taffy layout, semantic tree and Impeller renderer. Add native window hosts, GPU presentation targets and platform defaults to the existing controls. Use the OS for window management, text input, accessibility and system pickers. CrownUI draws ordinary controls. This gives applications the automatic, context-sensitive behavior of SwiftUI's [toggle styles](https://developer.apple.com/documentation/swiftui/togglestyle/automatic) and [picker styles](https://developer.apple.com/documentation/swiftui/pickerstyle/automatic). It does not require Swift or a native widget object for each view.

**Start with P0.** Prove that the pinned libraries draw text and a control on real hardware before committing to each port. The release unit is an OS, CPU architecture, window system and tested GPU path. A successful build alone earns no acceleration claim.

- [Adaptive controls](platform-controls.md) specifies the authoring interface, behavior by platform and widget migration.
- [Native ports](platform-ports.md) specifies build isolation, lifecycle, GPU selection, OS integration and recovery.
- [Cross-platform CI/CD](platform-ci.md) defines the GitHub Actions matrix, physical GPU jobs and release checks.
- [Verification and release](platform-validation.md) specifies fixtures, hardware, performance gates, packaging and rollback.

## Support matrix

**PROPOSED.** Start with x86-64 and ARM64. Treat 32-bit x86 as a separate deliverable with its own feasibility gate below. Target native macOS on both Mac families. Cover Linux on Apple silicon separately. These are candidate minimum environments for testing. Confirm them during P0 against the actual binaries, system libraries and devices.

| Target | Rust target | First environments to qualify | GPU presentation in order |
|---|---|---|---|
| Linux x86-64 | `x86_64-unknown-linux-gnu` | CrownOS, Ubuntu 24.04 and Debian 13, Wayland | Vulkan, then EGL with hardware GLES |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | GNU/Linux Wayland on a non-Qualcomm board, Snapdragon X and Apple silicon | Vulkan, then EGL with hardware GLES |
| Windows x86-64 | `x86_64-pc-windows-msvc` | Windows 11, integrated and discrete GPUs | Impeller GLES through ANGLE on hardware D3D11 |
| Windows ARM64 | `aarch64-pc-windows-msvc` | Windows 11 on Arm, Snapdragon X | Same D3D11 path with ARM64 libraries throughout |
| M-series Mac | `aarch64-apple-darwin` | macOS 14 and a current compatible macOS | Metal through `CAMetalLayer` |
| Intel Mac | `x86_64-apple-darwin` | macOS 14 on a Metal-capable Intel Mac and its latest supported OS | Metal on the actual Intel or AMD GPU |
| Android | `aarch64-linux-android` | Android 10 (API 29) through current, `arm64-v8a` phone, tablet and resizable window | Vulkan, then EGL with hardware GLES |
| Android test build | `x86_64-linux-android` | `x86_64` emulator for packaging and lifecycle | Emulated GPU results count only as functional tests |

**Snapdragon is a hardware qualification requirement on three hosts.** Use a Snapdragon phone with Adreno for Android, a Snapdragon X PC for native Windows ARM64 and a supported Snapdragon X board for Linux ARM64. Test Linux on X1E80100 and X1P42100 where the OS boots with an accelerated driver. Publish each board result separately. Always select the UI by host and context. Select graphics by surface and device capabilities. A GPU, CPU tuning profile or NPU cannot identify the correct controls.

**Linux coverage.** Preserve the current CrownOS Wayland backend and test ordinary compositors without Crown protocols. Add an X11 compatibility build for both Linux architectures in P4. Qualify it separately. Linux on M-series hardware uses Linux drivers. The workspace guide `crownos/platforms/README.md` describes CPU tuning. These profiles do not provide a macOS binary or a GPU driver.

**32-bit x86.** Track `i686-pc-windows-msvc` and `i686-unknown-linux-gnu` explicitly. The pinned SDK release has no Windows or Linux i686 archive. Begin the [compatibility investigation](platform-ports.md#32-bit-x86-compatibility) in P0. Do not describe x86-64 results as 32-bit support. The first ARM releases target AArch64. A 32-bit Arm ABI would require separate SDK and device qualification.

## What exists and what must change

**VERIFIED · Source audit at CrownUI `38083738c75e`.** No new OS port is implemented by this plan.

| Existing seam | Finding | Planned change |
|---|---|---|
| [Facade](../crownui/src/run.rs) and [exports](../crownui/src/lib.rs) | `run` and `run_windows` require both `wayland` and `impeller`. The event loop selects a Vulkan driver using the compositor device. | Keep both desktop calls. Select the host inside CrownUI. Keep `run_surfaces` and driver selection local to Wayland. |
| [Window platform](../windowing/src/platform.rs) and [surface](../windowing/src/surface.rs) | The contracts already cover windows, capabilities, input, clipboard, timing and stoppable waits. `resumed` assumes first creation. | Add repeatable attach and detach, OS settings, insets, Back, host commands and native accessibility registration. |
| [Runner](../runtime/src/runner.rs), [window](../runtime/src/window_runner.rs) and [UI](../view/src/ui.rs) | A window has its own UI and render thread. `Ui::new` builds the root before `open` knows the real window. | Seed defaults before mount. Update window-specific facts before first paint. Keep the UI through surface loss. |
| [Graphics](../graphics/src/backend.rs) and [Impeller](../impeller/src/renderer.rs) | The generic renderer accepts raw handles but immediately extracts [Wayland pointers](../impeller/src/target/wayland.rs). | Reuse text, drawing, composition and caches. Replace the native target selection and add presentation diagnostics. |
| [Kit](../widgets/src/kit/mod.rs) and [theme](../widgets/src/kit/theme/environment.rs) | The kit already inherits a reactive palette. Control metrics, gestures, text and placement often remain fixed. | Add adaptive defaults and context to existing builders. Keep app state and semantic ownership stable. |
| [Accessibility](../accessibility/src/adapter.rs) | The exporter drives `accesskit_unix`. Registration currently gets a name and wake callback. | Give registration a host window and the necessary OS events. Reuse the exporter and action path. |
| [Workspace](../crownui/Cargo.toml) and [published crate](../xtask/bundle/manifest.toml) | Linux assumptions occur in both manifests, sibling sources, shader tools and CI. | Validate the workspace and a clean app consuming the packaged crate on each target. |

**INFERRED.** Extending Impeller at the presentation seam has the lowest initial migration cost. It preserves paragraph metrics, caching, shadows, paths, blur and the existing render thread. The [standalone SDK](https://github.com/flutter/flutter/blob/master/engine/src/flutter/impeller/toolkit/interop/README.md) and [pinned release](https://github.com/coderedart/impellers/releases/tag/a_0.5.15) justify a hardware trial. The [local checks](platform-validation.md#planning-evidence) establish file availability and shader compilation only.

**UNKNOWN.** Actual frame pacing, font fallback, GPU and driver compatibility, native accessibility quality and installed size are open on the new hosts. In particular, prove Windows ARM64 ANGLE, Intel Metal, Android surface teardown and Linux ARM presentation before declaring support.

## One shared application

**PROPOSED.** Use this as the first acceptance example. The control builders exist today. `kit::window_header` is a proposed helper that owns the title and decoration slots. The same view function is passed to desktop `crownui::run` or the Android host. There is no OS branch in the view.

```rust,ignore
use crownui::{kit, prelude::*};

fn preferences() -> impl View {
    component(|cx| {
        let sync = cx.signal(false);
        let name = cx.signal(String::from("Reading"));
        let formats = cx.signal(vec!["Compact".into(), "Detailed".into()]);
        let format = cx.signal(Some(0_usize));

        vstack((
            kit::window_header("Preferences"),
            kit::section("Library", (
                kit::setting_row("Name", kit::text_input(name).label("Name")),
                kit::setting_row("Sync", kit::toggle(sync).label("Sync")),
                kit::setting_row("Layout", kit::select(formats, format).label("Layout")),
            )),
        ))
    })
}
```

The header supplies `title_bar_spacer()` and `window_controls()` in a client-drawn desktop frame. It coordinates with native captions on Windows and macOS. It supplies a top app bar on Android. Resizing must preserve the selected format, edited text, caret, open page and keyboard focus. The same semantic action must change the setting exactly once.

## Work sequence

**PROPOSED · Effort estimates.** Each row can be split into small changes in the owning modules. Merge the tests with each feature. The effort column counts engineer-weeks including native integration and test work. It assumes access to the hardware and reuse of Impeller.

| ID | Prerequisites | Owner and deliverable | Exit condition | Effort |
|---|---|---|---|---|
| P0 | None | Graphics and build engineers start the desktop CI matrix, record baselines, inspect ABIs and try a small real window on each host. Start with Windows ARM64 and Android detach. | Record the core test results and physical GPU evidence or the precise blocker and alternate experiment for each host. | 2–3 |
| P1 | P0 build inventory | Build engineer isolates Linux dependencies, target features, host tools, SDK and bundle. | The minimal facade and the native dependency graph pass the [build checks](platform-validation.md#build-and-package-checks). Existing Linux feature sets still work. | 3–5 |
| P2 | P1 | Runtime and graphics engineers implement lifecycle, surface ownership, recovery, timing and acceleration reports. | Injected loss, duplicate resume, close during a wait and two-window tests pass. Linux still presents on both GPU paths. | 5–8 |
| P3 | P1 | Kit and input engineers add the environment, command mapping, settings example, adaptive header, button, toggle, text input and select. | Switch styles, input and size live without losing user state. Verify the same example in nested crownpositor. | 5–8 |
| P4 | P2, P3, Linux P0 pass | Linux engineer qualifies x86-64 and ARM64, ordinary Wayland, Crown protocols and a separate X11 path. | Report each session and GPU path, including Snapdragon and Linux on Apple silicon. Preserve shell apps and static builds. | 4–7 |
| P5 | P2, P3, Windows P0 pass | Windows engineer delivers Win32, ANGLE, DPI, editing, commands, accessibility and packaging. | Install and exercise the same app on x64 and native Snapdragon ARM64. Verify Narrator and hardware D3D11. | 6–10 |
| P6 | P2, P3, Mac P0 pass | Mac engineer delivers AppKit, Metal, menus, text, accessibility and Universal 2 packaging. | Run each slice on its own hardware. Verify VoiceOver, Retina scaling and display migration. | 6–9 |
| P7 | P2, P3, Android P0 pass | Android engineer delivers the activity, surface, lifecycle, IME, Back, touch, accessibility and packaging. | Install a release build on Adreno and another GPU family. Pass rotation, restore, TalkBack and 16 KB tests. | 9–14 |
| P8 | P3 and a working host for each style | Kit and accessibility engineers migrate the [remaining control groups](platform-controls.md#control-migration). | Every exported control has a reviewed default, native handoff or documented capability limit. Each portable group passes on every host. | 10–16 |
| P9 | P4–P8 for each advertised route | Release engineer and QA qualify performance, verify clean consumer builds and rehearse gated publishing and rollback. | Confirm [CI/CD blocks incomplete releases](platform-ci.md#evidence-and-release-gating) and publish the tested support matrix using the [release checklist](platform-validation.md#release-checklist). | 5–8 |

P2 and P3 can proceed together. P4 through P7 can proceed independently after their shared prerequisites. Start P8 with the first working hosts and finish it on each remaining host. The initial scope totals **55–88 engineer-weeks**. Re-estimate after P0 and P3. This estimate excludes a new rendering engine, 32-bit SDK work, hardware procurement and optional media ports. A failed platform trial blocks that route. Keep proven routes available.

### Continuous testing

Start with [six desktop test jobs](platform-ci.md#hosted-matrix) in P0. Add Android ARM64 packaging and an x86-64 emulator, then test the adaptive gallery as each port lands. Run the same scenes on physical GPUs nightly and on release candidates. Require each advertised route to pass on the candidate before publishing. Include workflow development in the milestone estimates. Confirm device access and operating costs separately in P0.

## Scope and rollout

1. **Developer preview.** Preserve existing CrownOS defaults and public builder names. Gate new hosts and style overrides behind opt-in features until P3 passes. Supply an example, dependency list and failure report for each host.
2. **Platform beta.** Enable automatic defaults in the packaged examples on a host after its P4–P7 gate. Keep a scoped Crown style for applications that require fixed visuals. Include the supported OS versions, GPU paths, input, text and accessibility limits.
3. **Default support.** Make a plain `cargo add crownui` select the qualified desktop host. Supply the corresponding Android Gradle template. Review public interface snapshots and use a breaking release for any incompatible change. Retain old Linux feature combinations. Move dependent CrownOS apps only after CrownUI reaches `main`.
4. **Optional integrations.** Keep shell layers, output management, DMA-BUF import, the Unix MCP server and PipeWire capture capability-gated. A portable app can use the controls, images and live frame interface without those dependencies. Track camera, microphone, agent transports and compositor features separately in the [port plan](platform-ports.md#optional-integrations).

**Next implementation task.** In an isolated CrownUI checkout, add a test-only `platform_probe` using the existing draw commands and a documented synthetic settings scenario. Record the Linux Vulkan and forced GLES baselines in private nested crownpositor. Use the same scene to check a native ARM64 Windows window with ANGLE and an Android surface destroy and recreate cycle. Record a failure as a P0 result. Do not switch the public default until the applicable gates pass.
