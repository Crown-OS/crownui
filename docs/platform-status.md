# Build and qualify CrownUI applications

This branch adds Windows, macOS, Android and X11 hosts. The [original plan](platform-plan.md) describes the longer roadmap. This guide covers the code that is in the branch. A compiled target still needs a passing device run before release.

## Target selection

| Host | Rust target | Window system | Rendering path |
| --- | --- | --- | --- |
| Linux x64 | `x86_64-unknown-linux-gnu` | Wayland or X11 | Vulkan with GLES fallback on Wayland, GLES on X11 |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | Wayland or X11 | Same paths as Linux x64 |
| Windows x64 | `x86_64-pc-windows-msvc` | Win32 | ANGLE with D3D11 hardware |
| Windows ARM64, including Snapdragon X | `aarch64-pc-windows-msvc` | Win32 | Native ARM64 ANGLE with D3D11 hardware |
| Apple silicon | `aarch64-apple-darwin` | AppKit | Metal |
| Intel Mac | `x86_64-apple-darwin` | AppKit | Metal |
| Android ARM64, including Snapdragon | `aarch64-linux-android` | NativeActivity | EGL and GLES 3 |
| Android emulator | `x86_64-linux-android` | NativeActivity | EGL and GLES 3 |

Here x64 means x86-64. The pinned SDK has no i686 desktop archive. The ARM targets are 64-bit. A Snapdragon processor uses the host controls for its OS. The test lab must verify the GPU and driver separately.

## Run the shared view

Follow [source setup](../README.md#setup-from-source). Use the pinned Rust toolchain and build one target per Cargo invocation. Use the [Android project](../examples/android/README.md) for a phone or emulator.

```sh
cargo build --locked -p crownui --example preferences
cargo run --locked -p crownui --example preferences
```

- Linux uses Wayland when the process has a Wayland display or socket. For a dedicated X11 build use `--no-default-features --features native,impeller,tokio`. Install Xlib, EGL, GLES 3, XKB and the drivers for the GPU.
- Windows requires the MSVC toolchain. Place matching builds of `libEGL.dll` and `libGLESv2.dll` beside `preferences.exe` before launch. Use the same architecture for the application, Impeller and ANGLE. The repository does not redistribute ANGLE.
- macOS requires the Xcode command line tools and a Metal device. The host creates the layer on the main thread and the renderer presents on the window's render thread.
- For distribution include the matching Impeller shared library. Check the loader paths for the packaged app. The test harness uses the SDK's library directory. It does not sign or notarize an application.
- Android uses the same [Preferences view](../crownui/examples/preferences.rs) inside a Rust shared library. The APK packages both ABIs. The debug project enables `gpu-probe` to report the current GLES renderer to the `CrownUIProbe` log tag after the first swap on each new surface.

## Extend the controls

Keep state and event handlers in the view. The host supplies the environment. A style selects geometry, typography, palette and presentation. CrownUI draws the controls. The host still owns system commands, input and the window frame.

```rust
use crownui::{kit, prelude::*};

fn settings() -> impl View {
    component(|cx| {
        let metrics = kit::ControlStyle::Windows.metrics(HostPlatform::Windows);
        kit::provide_control_style(cx, kit::ControlStyle::Custom(kit::ControlMetrics {
            button_height: 44.0,
            ..metrics
        }));
        let enabled = cx.signal(false);
        vstack((kit::window_header("Settings"), kit::toggle(enabled)))
    })
}
```

Omit the override for automatic adaptation. The returned style signal can change while the view is mounted. Use `kit::use_control_style(cx)` inside a new control, then read its metrics in a binding or painter. Use `Cx::window_size()` for the logical content size. Use `Cx::observe_size` for a card or pane. Explicit modifiers take precedence over control defaults. Use `AppConfig::color_scheme` to pin the appearance.

Buttons, switches, editors, sliders, search, selectors and settings rows use adaptive metrics. A selector with a touch target opens a sheet below 600 logical pixels. A wider window uses an anchored list. `kit::navigation_split` shows one pane below 600, a compact menu from 600 to 839 and a full sidebar at 840 or above. It retains both pane trees and transfers focus away from a hidden pane. See [the control tests](../widgets/tests/kit_adaptive.rs) for state, selection, style precedence and keyboard behavior.

## Run the checks

```sh
cargo fmt --check
cargo xtask layers
cargo xtask shaders --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask bundle
python3 -B scripts/test_qualification.py
```

With a running Wayland session, Crownpositor and an installed GPU driver, use these additional tests. The nested launcher uses a private runtime directory and config directory. Set `CROWN_COMPOSITOR` to the compositor binary if it is outside PATH. Prebuild the test binaries before the timed runs.

```sh
cargo test -p impeller --test gles_window --test vulkan_window --no-run
CROWNUI_REQUIRE_GPU=1 CROWNUI_RENDERER=gles python3 scripts/nested-test.py cargo test -p impeller --test gles_window -- --ignored --nocapture
CROWNUI_REQUIRE_GPU=1 CROWNUI_RENDERER=vulkan python3 scripts/nested-test.py cargo test -p impeller --test vulkan_window -- --ignored --nocapture
xvfb-run -a cargo test -p impeller --test x11_window -- --ignored
xvfb-run -a cargo test -p windowing --lib two_native_windows_open_redraw_and_close -- --ignored
```

## CI and release gates

[CI](../.github/workflows/ci.yml) runs the workspace checks and [hosted platform tests](../.github/workflows/platform-tests.yml). Each desktop job checks its Rust host triple, runs the component tests and links the two examples against the candidate archive. The Android job builds a debug APK from the same candidate, checks the ELF libraries, then checks screenshots and process continuity across Home and resume. Xvfb and emulator results establish functionality only.

The [nightly workflow](../.github/workflows/platform-nightly.yml) also runs [device qualification](../.github/workflows/hardware.yml) when the lab is enabled. On a protected main branch, enable the lab only after the following setup.

1. Register isolated, disposable self-hosted runners with `crownui-gpu` and one device label from [the runner list](../.github/actionlint.yaml). Restrict access to the trusted release and nightly workflows. Do not run pull request code in the lab.
2. Install the native Rust toolchain, Python 3, curl, archive tools and the required platform libraries. Run an interactive desktop session. Set `CROWNUI_TEST_GPU` to a stable part of that machine's actual device name. Linux requires a working Wayland session and Crownpositor. The Windows runner needs `CROWNUI_ANGLE_DIR` with the matching ANGLE DLLs.
3. Use a Snapdragon X Windows host and a Snapdragon Linux ARM64 board with accelerated graphics. The dedicated jobs check for Adreno. Install ADB and Pillow on the Android runner. Set `CROWNUI_TEST_DEVICE_SERIAL` to the exact serial of a disposable Snapdragon handset. See [device test scope](../examples/android/README.md).
4. Protect the release tag pattern `v*` and main. Set the repository variable `CROWNUI_GPU_LAB` to `enabled`. Run [Publish](../.github/workflows/publish.yml) manually from protected main for a rehearsal. Only a version-matched tag push can publish to crates.io. Missing lab configuration or failed qualification blocks new releases. No release credentials are passed to the test jobs.

The desktop probe requires a reported presentation on the expected API and adapter and completion of 60 animation callbacks. The Android handset must report Adreno in both SurfaceFlinger and the application. These are smoke checks. Use the [validation plan](platform-validation.md) for sustained performance, memory and battery qualification.

## Remaining limits

- Windows, macOS and Android use the shared semantic tree. The existing screen reader bridge is Linux AT-SPI. UI Automation, VoiceOver and TalkBack adapters remain open.
- Android currently uses GLES, an application-local text clipboard and one window per NativeActivity. Surface recreation preserves mounted state. A second activity event loop after full activity destruction in the same process remains a winit limitation.
- The remaining kit controls inherit the common palette. Some still use fixed geometry. System font scaling and native system menus and pickers remain open.
- Desktop host timing uses the monitor refresh rate when the host has no presentation callback. Device-specific pacing, 32-bit ports, Android Vulkan, and application store delivery remain separate work.
