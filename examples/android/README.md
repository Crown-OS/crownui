# CrownUI Preferences for Android

This NativeActivity uses the same Rust view as `crownui/examples/preferences.rs`.
Gradle packages the Rust library and Impeller for arm64-v8a and x86_64.

Install JDK 17, Gradle 8.13, Android SDK 35 and the Android NDK. Set
`ANDROID_HOME` to the SDK and `ANDROID_NDK_HOME` to the NDK directory.
From the CrownUI repository, run these commands.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
gradle -p examples/android assembleDebug
adb install -r examples/android/build/outputs/apk/debug/android-debug.apk
adb shell am start -n org.crownos.preferences.smoke/android.app.NativeActivity
```

Use a device or emulator with GLES 3.0. Toggle a setting, switch to the
home screen and open the app again. The setting must survive surface
recreation while the activity is alive. Rotate the screen and check that
the controls stay within the window and still respond to touch.

To check the APK on a disposable emulator, install Pillow and run
`python3 examples/android/smoke_test.py`. This checks the libraries in the
APK, starts the activity, checks for visible content and compares frames
before and after the app returns from the background.

The host supports replacing the Android surface while the activity lives.
Winit 0.30 permits one event loop per process. A second NativeActivity
launch in the same process after full destruction is not supported.

By default the smoke test selects an emulator with `adb -e`.
For a dedicated, disposable Snapdragon test device, set
`CROWNUI_TEST_DEVICE_SERIAL` to its exact ADB serial. This opts into APK
installation, screen capture and stopping the sample on that device. The
test rejects a mismatched serial, emulator, non-ARM64 ABI, or a
SurfaceFlinger GLES renderer that does not report Adreno.

Debug builds use the separate `org.crownos.preferences.smoke` application ID.
When a new CI signing key prevents an update, the test uninstalls only this
debug package and retries once. To run the offline checks without ADB,
install Pillow and run `python3 examples/android/test_smoke.py`.
