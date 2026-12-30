# Platform verification and release

[Implementation plan](platform-plan.md) · [Adaptive controls](platform-controls.md) · [Native ports](platform-ports.md)

**PROPOSED · P0–P9.** Qualify each OS, architecture, window system and GPU path independently. Pass the same user tasks with the same data. Check native behavior on the named host. Keep build results, simulated behavior, physical GPU evidence and product targets separate.

## Planning evidence

**VERIFIED · 29 December 2026.** These checks used CrownUI `38083738c75e`. They changed no tracked shader or product code.

| Check | Observed result | What is still unknown |
|---|---|---|
| Renderer dependency | The downloaded [`impellers` 0.4.3 source archive](https://static.crates.io/crates/impellers/impellers-0.4.3.crate) matched [Cargo.lock](../Cargo.lock). Its `build.rs` selects release `a_0.5.15`. The Rust interface includes `new_metal` and `wrap_metal_drawable`. | Whether each binary supports the required surface path at runtime. |
| Native library inventory | The [release asset list](https://api.github.com/repos/coderedart/impellers/releases/tags/a_0.5.15) and ZIP directory records show dynamic and static Impeller libraries for `linux`, `windows`, `darwin` and `android`, each in `_x64` and `_arm64` archives. Neither Windows archive lists ANGLE DLLs. No Windows or Linux i686 archive is listed. | Only the local Linux x64 SDK ZIP was checked end to end against the release digest. Verify all other complete archives, dependencies and licenses before use. |
| Android and Linux ARM ELF headers | Read the shared library headers by byte range from `android_arm64.zip`, `android_x64.zip` and `linux_arm64.zip`. Each reported the expected machine. Every loadable segment had 65,536-byte alignment and matching file and virtual offsets modulo 16,384. | Full library loading, static linking, other dependencies, APK alignment, real page sizes and GPU operation. |
| Shader compiler | In a temporary directory, the cached Linux x64 compiler reproduced both committed shader files byte for byte. Adding `--runtime-stage-metal` succeeded for both. `flattened_path.iplr` grew from 23,984 to 31,760 bytes and `rounded_box.iplr` from 31,976 to 42,320 bytes. | Metal pipeline creation, rendering quality and performance on Apple and Intel GPUs. |
| Baseline performance | [Earlier Wayland results](impeller.md) cover one AMD system. [Frame benchmarks](performance.md) measure retained work separately from GPU rendering. | No new device benchmarks, native launches or nested compositor tests were run for this planning pass. |

To repeat the shader check, start in the CrownUI repository with the verified Linux x64 SDK cache. Use a fresh output directory. Compare the baseline files and keep all experiment outputs outside the source tree.

```sh
set -eu
output=$(mktemp -d)
compiler="$PWD/.impeller_cache/linux_x64/bin/impellerc"
for name in flattened_path rounded_box; do
  for mode in baseline metal; do
    set -- --runtime-stage-gles --runtime-stage-gles3 --runtime-stage-vulkan
    if [ "$mode" = metal ]; then set -- "$@" --runtime-stage-metal; fi
    "$compiler" "$@" --iplr --input-type=frag \
      --input="$PWD/impeller/shaders/$name.frag" \
      --sl="$output/$name-$mode.iplr" --spirv="$output/$name-$mode.spv"
  done
  cmp "impeller/shaders/$name.iplr" "$output/$name-baseline.iplr"
done
wc -c "$output"/*.iplr
```

## Build and package checks

Follow the [CI/CD plan](platform-ci.md) for runner selection, the hosted test matrix, device scheduling and publication. Use the criteria below to decide which results qualify each target.

**PROPOSED.** Keep the existing [Linux CI job](../.github/workflows/ci.yml) and [sibling checkout](../.github/actions/setup/action.yml). Record exact revisions for CrownUI, crownos-config, crownos-protocols, crownos-ipc and crownos-voice. Add native Windows and macOS jobs, GNU ARM64 and Android NDK builds. Keep GPU tests on identified hardware. Run sensitive signing jobs only in the release environment.

| When | Required checks |
|---|---|
| Every change | Format changed files, run changed-crate checks, layer checks, behavioral tests, API review, shader check and Linux bundle. Exercise headless and portable configurations. Inspect `cargo tree -e features --target <triple> -p crownui` for unwanted host dependencies. |
| Each port change | Check the facade for the target with default features off and on. Build and link a release example. Test accessibility enabled and disabled and supported dynamic and static SDK choices. Run negative tests for incompatible options. Compile only relevant packages on other hosts. |
| Each milestone | Run every new feature inside private nested crownpositor with the target style and synthetic input. Then run its native counterpart on the target host. A simulated style can establish layout behavior only. |
| Nightly and release candidate | Run the device matrix, accessibility tasks, fault injection and matched performance tests. Unpack the generated `.crate` into a clean consumer with no sibling checkouts. Build, install, launch, upgrade and remove its example on each host. |
| Before promotion | Repeat from a clean cache and a verified offline cache. Check the lockfile, native dependency list, symbols, legal notices, SDK digests, package architecture and target-specific public interfaces. |

Use the existing commands on a configured Linux build host. Keep separate baseline names per revision. Review intentional public interface changes before updating the snapshots.

```sh
cargo xtask check
cargo xtask layers
cargo xtask api --check
cargo xtask shaders --check
cargo test --workspace --locked
cargo check --locked -p crownui --no-default-features
cargo check --locked -p crownui --no-default-features --features wayland,impeller,static,tokio
cargo xtask bench --save-baseline "platform-$(git rev-parse --short HEAD)"
cargo xtask bundle
```

Use [`cargo xtask bench`](../xtask/src/command/bench.rs) to compare CPU work at 256, 1,000 and 10,000 nodes. It cannot measure GPU time. Extend the existing [benchmark suite](../benchmarks/README.md) with OS-specific capture instead of relying on Wayland traces and `/proc` everywhere.

### Nested crownpositor

Use the private display setup in `crownpositor/scripts/check-frames.py` and `crownpositor/docs/build.md` as the model. From the sibling checkout build `cargo build -p compositor --bin compositor --example multi_monitor_probe`. Give the nested compositor a private runtime and configuration directory, the host display's absolute socket path, `CROWN_BACKEND=winit` and one or two outputs. Wait for the new socket. Point only the fixture processes at that private socket. Isolate all test preferences and use synthetic data.

Run these existing tests from CrownUI within that environment. Then run the proposed `platform_probe` and Preferences gallery for every affected behavior. Stop only the test processes. Keep the display logs and screenshots with the result.

```sh
cargo test -p impeller --test vulkan_window -- --ignored --test-threads=1
CROWNUI_RENDERER=gles cargo test -p impeller --test gles_window -- --ignored --test-threads=1
```

Also run the sibling's `nested_multi_monitor` and frame comparison checks for display or damage changes. Check focus, resize, minimize, close, two independent windows, output removal, layer surfaces, blur fallbacks, theme reload and the existing `kit_gallery`. Exercise a settings app and a shell app with their current feature sets. Verify the client header has a functioning close action. Keep the live desktop untouched.

## Native device and behavior tests

**PROPOSED.** For each listed route, record `untested`, `build only`, `functional`, `hardware verified`, `release qualified` or `blocked`. Require a device trace and visible output for hardware verification. A build runner, virtual machine or software rasterizer can establish functional results.

| Device set | Minimum physical evidence | Native tasks |
|---|---|---|
| Linux x86-64 | Integrated Intel or AMD, plus discrete GPU. Cover both graphics paths, CrownOS and a standard Wayland session. | Orca, text input, clipboard owners, fractional scale, two displays and no Crown protocols. Test X11 independently. |
| Linux ARM64 | Non-Qualcomm board, Apple silicon running Linux and Snapdragon X with known driver and board ID. | Force each available GPU route. Check device selection, EGL fallback, suspend, hotplug and X11 where available. |
| Windows x64 | Integrated and discrete GPUs, mixed display scales | Narrator, IME, shortcuts, Snap, Alt+F4, high contrast and display scaling from 100% to 200%. |
| Windows ARM64 | Snapdragon X laptop, native process and libraries | Confirm hardware D3D11, touch, keyboard, power mode, dock and resume. Reject x64 emulation as ARM64 evidence. |
| macOS arm64 and x86_64 | One M-series Mac and one physical Intel Mac with Metal | VoiceOver, marked text, app menus, sheet focus, Cmd+W and Cmd+Q, Retina and external display changes. |
| Android ARM64 | Snapdragon with Adreno, a non-Adreno device and a large or foldable screen. Include 4 KB and 16 KB configurations. | TalkBack, IME, touch plus mouse, Back cancellation, rotation, split screen, process restore, thermal load and forced GLES. |
| 32-bit x86 | Matching process, graphics stack and OS per supported target | Repeat the desktop suite with allocation limits, large image rejection and real 32-bit native dependencies. |

### Shared fixtures

1. **Preferences.** Run the [acceptance example](platform-controls.md#acceptance-example) through `crowntest`, native input and accessibility. Compare final values, selection, action counts and logical focus. Save distinct visual references for each platform. Do not require identical pixels across platforms.
2. **Text and layout.** Exercise 320, 599, 600, 839, 840 and 1,280 logical units of width, short landscape windows, 1× to 2× text and fractional display scales. Test light, dark, forced contrast, reduced motion, right-to-left layout, long translations, Hindi, Arabic, CJK, emoji and secure fields. Verify caret placement, clipping, input method commits and accessible names.
3. **Graphics.** Extend [the draw command test](../impeller/src/translate/mod.rs) to a real surface. Cover every [draw command](../graphics/src/draw_list.rs) and [composition operation](../graphics/src/composition.rs), including tilt, clips, shadows, backdrop blur, gradients and streamed image replacement. Compare a full repaint with the retained result at matched scale. Mask only documented platform font differences. Check resource release and shader fallback.
4. **Lifetime and failure.** Run 100 attach, resize, hide, detach and resume cycles, including redundant events and close while waiting. Inject an invalid extent, missing library, shader failure, denied clipboard request, canceled picker, surface loss, device removal and memory pressure. Require correct fresh output or a clear failure. Reject a stale present, duplicate action, deadlock or leaked window.
5. **Real work.** Measure idle, a 10,000-row lazy list scroll, a text-heavy settings form, a sheet animation, a blurred card and two independently active windows where supported. Reuse the existing `counter`, `todo`, `glass_card` and `kit_gallery` examples. Include a production CrownOS app in the final comparison.

## Hardware and performance gates

**PROPOSED targets.** Establish the baseline on the same device, power mode, scale, resolution, refresh and driver as the candidate. Use release builds. Separate cold launch from warm runs. Alternate baseline and candidate for at least five matched runs of 60 seconds after warm-up. Include a ten-minute mobile run to expose sustained costs. Reject comparisons with different visible outcomes.

- **Acceleration.** Record device and driver from the active Vulkan physical device, EGL renderer, ANGLE/DXGI adapter or Metal device. Confirm GPU work for the test window and actual presentation in a native trace. Use Linux driver counters and presentation feedback, Windows ETW, Xcode Metal capture or Android Perfetto. Exclude WARP, SwiftShader, llvmpipe, lavapipe and unknown adapters from hardware passes. Require zero full-frame CPU readbacks during ordinary interaction.
- **Frame delivery.** At 60 Hz the interval is 16.67 ms. At 90 Hz it is 11.11 ms. At 120 Hz it is 8.33 ms. Target p95 active CPU frame work and p95 GPU work each below one interval, fewer than 1% missed deadlines during continuous scrolling, and p95 input to visible update within two intervals. Measure missed displays independently of submit times. Report the highest passing refresh per device. Require a 60 Hz pass for the baseline scenes.
- **Idle and load.** After settling, require zero self-scheduled frames for 30 seconds in a static or hidden window. Separate necessary OS callbacks. Record median and p95 startup, CPU time, wakeups, peak resident memory, GPU allocation, upload bytes, changed boundaries and power or thermal state. Check that caches settle after repeated navigation and resources return to baseline after closing.
- **Regression.** Investigate a reproducible increase over 5% in p95 CPU work, cold-start time or steady resident memory on matched Linux runs. Hold promotion until the cause is resolved or the accepted tradeoff is recorded. Keep uncapped throughput separate from display-paced tests.

Store one report per device and path with the source revisions, dependency digests, OS, hardware, driver, native ABI, renderer, fallback reason, scene, sample count, percentiles, trace location, screenshot, semantic assertions, known limits and owner. Mark unavailable measurements unknown. Do not infer GPU time from the render thread's wall clock.

## Release checklist

- [ ] The [release workflow](platform-ci.md#evidence-and-release-gating) has matching hosted and physical test reports for the candidate. Confirm that a failed, missing or stale result blocks publication in a rehearsal.
- [ ] All advertised OS, CPU and graphics routes have a matching report. List the minimum tested OS and driver per route. State any blocked boards or optional features explicitly.
- [ ] Ship a verified Rust crate, Linux dependency recipe, x64 and ARM64 Windows sample packages, signed universal Mac sample and Android Gradle library, APK and AAB examples. Include installation, native library lookup, offline cache, ABI and troubleshooting instructions.
- [ ] Update [quickstart](quickstart.md), [backends](backends.md), [windows](windows.md), [kit](kit.md), [accessibility](accessibility.md), [diagnostics](errors.md) and [performance](performance.md). Include a platform preview selector and the shared Preferences application.
- [ ] Verify default selection, explicit Crown styling, unsupported operations, real screen readers and release-package installation from an empty consumer project. Repeat the nested checks after each material fix.
- [ ] Keep the previous CrownOS release and its SDK available. Rehearse reverting a new default to the last qualified host, style or GPU route. Restore the previous app package if necessary. Publish a corrective crate version for consumers. Never silently switch a hardware claim to software.
- [ ] Land sibling changes on their own `main` branches before CrownUI consumes them. Merge CrownUI before dependent apps. Keep the workspace root and ISO release pins unchanged until a separate release decision.
