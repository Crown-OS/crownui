# Cross-platform CI/CD for CrownUI

[Implementation plan](platform-plan.md) · [Platform tests and release criteria](platform-validation.md) · [Native ports](platform-ports.md)

**PROPOSED.** Test every pull request on six desktop OS and CPU combinations. Build two Android ABIs and run the x86-64 app on an emulator. Run the same scenarios on physical GPUs nightly and before publishing. A release needs evidence for each platform and graphics path it advertises.

## Starting point

**VERIFIED · CrownUI `38083738c75e`.** [CI](../.github/workflows/ci.yml) runs formatting, layers, Clippy, workspace tests and bundling on Ubuntu. [Setup](../.github/actions/setup/action.yml) combines sibling checkout with Linux packages. [Publish](../.github/workflows/publish.yml) responds to `v*` tags and independently builds the bundle on Ubuntu. It has no dependency on a multi-platform result.

**VERIFIED · Local test on 29 December 2026.** The following first-stage command passed 117 unit tests with no failures or ignored tests on `x86_64-unknown-linux-gnu` using Rust 1.100.0 and fresh Cargo and target directories. The command exercises nine libraries without starting a window.

```sh
cargo test --locked --lib -p geometry -p input -p reactive -p motion -p graphics -p layouting -p semantics -p gesture -p taffy-layout
```

**UNKNOWN.** Other machines have yet to run this command. Confirm runner availability, minutes, access to sibling sources and the inventory of test devices during P0. No workflow or publication setting has changed.

## Workflows and triggers

**PROPOSED.** Keep the current workflow names for existing consumers. Share tests through [reusable workflows](https://docs.github.com/en/actions/how-tos/reuse-automations/reuse-workflows). All proposed paths below are relative to the CrownUI repository.

| Workflow | Trigger | Required outcome |
|---|---|---|
| `.github/workflows/ci.yml` | `pull_request`, push to `main` and [`merge_group`](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#merge_group) if the merge queue is enabled | Retain Linux workspace checks. Run the hosted matrix and nested compositor suite. Aggregate into one stable required check, `CrownUI / platform checks`. |
| `.github/workflows/platform-tests.yml` | `workflow_call` from CI, nightly and publish | Resolve inputs once, build the bundle, test every required matrix row, and return per-target artifacts and reports. Take the tested revision and test level as inputs. No publication credentials. |
| `.github/workflows/platform-nightly.yml` | Schedule `17 2 * * *` UTC and manual dispatch on reviewed `main` revisions | Test a fixed commit with the full feature combinations, clean installations, hardware checks, sustained load and comparison against the last qualified build. Show failures by device. |
| `.github/workflows/publish.yml` | Protected `v*` tag, plus a manual rehearsal that cannot publish | Check the version and source revision. Reuse the hosted tests, qualify that candidate on real devices, sign packages, verify installations, then publish. Block on missing evidence. |

Cancel superseded pull request jobs by pull request number. Keep releases serialized per version and never cancel a publish in progress. Set timeouts per job, keep other platforms running when one fails, and upload diagnostic artifacts even on failure.

## Hosted matrix

**PROPOSED.** Use the [documented GitHub runner labels](https://docs.github.com/en/actions/reference/runners/github-hosted-runners). Verify `runner.arch`, `rustc -vV` and the resulting binary architecture. Record the image revision because [runner images change](https://github.com/actions/runner-images). A Windows Server build does not qualify Windows 11 behavior. A hosted ARM64 machine cannot establish Snapdragon support.

Use this [matrix fragment](https://docs.github.com/en/actions/how-tos/write-workflows/choose-what-workflows-do/run-job-variations) inside the hosted job. It describes the intended coverage after the ports land. The entries are explicit to avoid invalid OS and architecture combinations.

```yaml
strategy:
  fail-fast: false
  max-parallel: 4
  matrix:
    include:
      - { id: linux-x64, runner: ubuntu-24.04, target: x86_64-unknown-linux-gnu, suite: linux }
      - { id: linux-arm64, runner: ubuntu-24.04-arm, target: aarch64-unknown-linux-gnu, suite: linux }
      - { id: windows-x64, runner: windows-2025, target: x86_64-pc-windows-msvc, suite: windows }
      - { id: windows-arm64, runner: windows-11-arm, target: aarch64-pc-windows-msvc, suite: windows }
      - { id: mac-arm64, runner: macos-26, target: aarch64-apple-darwin, suite: mac }
      - { id: mac-intel, runner: macos-26-intel, target: x86_64-apple-darwin, suite: mac }
      - { id: android-arm64, runner: ubuntu-24.04, target: aarch64-linux-android, suite: android-build }
      - { id: android-x64, runner: ubuntu-24.04, target: x86_64-linux-android, suite: android-emulator }
runs-on: ${{ matrix.runner }}
```

### What each job runs

1. **Resolve inputs.** At the start of the run, resolve the four existing sibling `main` revisions once. Record the exact commits and reuse them in all jobs. Preserve the side-by-side checkout. For nested tests add a compatible crownpositor and its required siblings. Split setup into common checkout, Rust, Linux, Windows, macOS and Android tasks. Keep Ubuntu package installation and TurboJPEG compilation in the jobs that use them.
2. **Build and test.** Run the nine-crate suite on each desktop host. Retain Linux's full CI and add the [API and shader checks](platform-validation.md#build-and-package-checks) on the designated host with their tools installed. After P1, run `cargo check --locked -p crownui --no-default-features --target <triple>`. Once a port is available, run its enabled tests and link the Preferences example in release mode. Inspect dependencies for foreign system libraries. Exercise accessibility on and off, supported static and dynamic SDK combinations and required Linux compatibility features nightly.
3. **Test the published form.** Assemble once with [`cargo xtask bundle`](../xtask/src/command/bundle.rs). Save the generated source directory, the `.crate` and their digests. Each target builds a clean fixture against the extracted crate without sibling repositories. The Android Gradle project consumes the resulting native library. Test installation and launch on a compatible host. Record any build-only result as such.
4. **Exercise the host.** Run the platform-specific checks below. Fail on zero executed tests, an unexpected skip, a wrong ABI or an unexpected renderer for a strict backend test. A software or virtual display is valid for functional testing only.

| Suite | Required tests |
|---|---|
| Linux | Run Wayland UI tests on a private headless Wayland display with nested crownpositor. Test forced GLES, Vulkan where available, shell controls, close, theme changes and output removal. Add an Xvfb X11 test when P4 lands. Run the existing [nested tests](platform-validation.md#nested-crownpositor) after every milestone. |
| Windows | Run native MSVC binaries. Check the PE architecture of the app, Impeller and ANGLE DLLs. Exercise event translation, keyboard focus, DPI changes, IME and UI Automation. Run window smoke tests when a desktop session is available. |
| macOS | Run tests natively on each architecture. Verify the deployment target, native libraries, menu commands, accessibility mappings and scale changes. Merge the tested slices, check them with `lipo -archs`, then launch the universal app on both Mac families. |
| Android ARM64 | Pin the NDK, JDK, Gradle and SDK versions. Build `arm64-v8a`, run JVM tests and lint, assemble the APK and AAB, inspect all native ABIs and [check ELF and APK alignment](https://developer.android.com/guide/practices/page-sizes). Send the candidate to physical devices. |
| Android x86-64 | Build `x86_64` and boot a pinned [managed emulator](https://developer.android.com/studio/test/managed-devices). Run [instrumented tests](https://developer.android.com/studio/test/command-line) for first frame, touch, editor, Back, rotation, surface replacement and saved state. Test API 29 and the latest qualified API nightly. |

Run the [Preferences task](platform-controls.md#acceptance-example) with all five style profiles in headless tests. Assert values, command counts, focus, layout, roles, enabled states and secure-field handling. Keep visual references per host, density, theme and font configuration. Upload expected, actual and difference images for reviewed changes. Never auto-accept snapshots in CI.

## Physical GPU and device tests

**PROPOSED.** Use a separately controlled device pool for reviewed main and release builds. Keep pull requests on isolated hosted runners. Follow [GitHub's runner guidance](https://docs.github.com/en/actions/reference/security/secure-use#hardening-for-self-hosted-runners). Public pull requests must have no path to dispatch arbitrary code to private machines. Use an isolated test controller that accepts only verified candidate artifacts from the permitted revision and workflow. Keep signing and publishing privileges out of the test pool.

| Device group | Required physical runs |
|---|---|
| Linux x86-64 and ARM64 | CrownOS and a general Wayland compositor. Test Vulkan and GLES separately, plus X11 where advertised. Include Intel or AMD, a discrete GPU, a non-Qualcomm ARM board, Apple silicon on Linux and supported Snapdragon X boards. |
| Windows x64 and ARM64 | Windows 11 integrated and discrete GPUs and a native ARM64 Snapdragon X PC. Check the real ANGLE D3D11 adapter and reject WARP. |
| Intel and M-series Mac | Launch the packaged universal app on physical Intel and Apple silicon hardware. Verify Metal, display scaling and the oldest supported macOS version per family. |
| Android ARM64 | Install on a Snapdragon Adreno phone, another GPU family and a large or foldable screen. Cover 4 KB and 16 KB configurations, Vulkan and forced GLES, rotation, Back, thermal load and restoration. |

Reserve one device per run. Use a clean test account or device profile, synthetic data and a real interactive display. Verify the reported CPU, GPU, driver and presentation path against the requested route. Collect the [shared fixtures](platform-validation.md#shared-fixtures) and [performance measurements](platform-validation.md#hardware-and-performance-gates). Record Snapdragon results on Android, Windows and Linux independently. Run the automated accessibility tree and action tests nightly. Attach a human screen-reader review for each OS family before promotion.

Mark an offline device as blocked. Retry an infrastructure failure once on an equivalent device with the same artifact. Preserve both results. A functional or performance failure requires investigation and another qualification run. Track i686 Windows and Linux separately until their [compatibility gate](platform-ports.md#32-bit-x86-compatibility) passes.

## Evidence and release gating

1. Store the required targets, enabled backends, minimum OS and device groups in a reviewed `ci/targets.toml` inventory. Generate the matrix from that inventory. The YAML above is the expected expansion. Check the inventory against the published support matrix. Reject an empty matrix, a missing required row or an unreviewed downgrade to optional.
2. Collect one uniquely named [workflow artifact](https://docs.github.com/en/actions/tutorials/store-and-share-data) per run, attempt and target. Include test counts and results, device identity, renderer trace, timing data, screenshots, binary checksums, source revisions, lockfile and SDK digests. Show links and failure reasons in the job summary. Key caches by host, target, compiler, dependencies, feature set and SDK. Never promote a cache as a release artifact.
3. Always run the aggregate check after its dependencies finish. Require success and complete matching reports for all mandatory rows. Reject failed, canceled, skipped, duplicate, stale or mismatched results. A required physical run must show hardware-backed presentation. On a pull request, require the hosted checks. On a release, also require real-device results for the exact candidate. Never reuse a green nightly result from another build.
4. On a release tag, confirm the version and that its commit belongs to the protected release history. Run the matrix on the tagged source. Stage platform packages and the Rust bundle, then verify their checksums independently. Limit signing and publishing jobs to [protected deployment environments](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments). Test installation of the final signed packages. If signing changes the contents, record both digests and qualify the final files.
5. Use the tested bundle source for the existing crates.io publish step. [Cargo publish](https://doc.rust-lang.org/cargo/commands/cargo-publish.html) packages the source again. Compare the packaged contents against the tested archive during rehearsal, keep inputs fixed for publication and verify the registry contents afterward. Stop on a version collision with different contents. Promote the tested sample packages and their checksums. On a regression, follow the [rollback checklist](platform-validation.md#release-checklist).

### Rollout by milestone

- **P0.** Preserve current Linux CI. Add the six desktop core test jobs, validate the proposed runner labels and dry-run the result collector. Inventory the devices. Report Android and unimplemented ports as pending.
- **P1–P3.** Add the target dependency checks, Android cross-builds, packaged-consumer fixture, nested crownpositor and adaptive behavior tests. Make each verified check mandatory as it becomes available.
- **P4–P7.** Add the host and emulator tests with each port. Start nightly hardware testing per qualified device. Require a complete report before advertising its route.
- **P8–P9.** Add the full widget gallery, accessibility evidence and performance comparisons. Rehearse publishing with no write permissions. Deliberately remove an expected report, substitute a software trace, fail a test and supply an older artifact in separate rehearsals. Each must prevent promotion. Require a successful complete rehearsal before enabling the publish gate.
