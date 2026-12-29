"""Verify launch and surface recreation on a disposable test device."""

from io import BytesIO
from pathlib import Path
import os
import re
import subprocess
import time
from zipfile import ZipFile

from PIL import Image, ImageChops, ImageStat


DEVICE = os.environ.get("CROWNUI_TEST_DEVICE_SERIAL", "").strip()
PACKAGE = "org.crownos.preferences.smoke"
COMPONENT = PACKAGE + "/android.app.NativeActivity"
APK = Path(__file__).parent / "build/outputs/apk/debug/android-debug.apk"


def adb(*args):
    selector = ["-s", DEVICE] if DEVICE else ["-e"]
    return subprocess.check_output(["adb", *selector, *args], timeout=90, stderr=subprocess.PIPE)


def validate_device():
    if DEVICE and adb("get-serialno").strip() != DEVICE.encode():
        raise RuntimeError("ADB selected a different device")
    emulated = any(
        adb("shell", "getprop", prop).strip() == b"1"
        for prop in ("ro.kernel.qemu", "ro.boot.qemu")
    )
    if not DEVICE:
        if not emulated:
            raise RuntimeError("Use a disposable Android emulator")
        return
    if emulated or adb("shell", "getprop", "ro.product.cpu.abi").strip() != b"arm64-v8a":
        raise RuntimeError("The hardware job requires a physical ARM64 device")
    graphics = adb("shell", "dumpsys", "SurfaceFlinger")
    if not re.search(rb"^\s*GLES:[^\n]*\bAdreno\b", graphics, re.I | re.M):
        raise RuntimeError("SurfaceFlinger did not report an Adreno GLES driver")
    print("Verified an ARM64 device with an Adreno GLES driver")


def assert_libraries(apk):
    with ZipFile(apk) as archive:
        for abi in ("arm64-v8a", "x86_64"):
            for library in ("libimpeller.so", "libcrownui_preferences.so"):
                with archive.open(f"lib/{abi}/{library}") as binary:
                    if binary.read(4) != b"\x7fELF":
                        raise AssertionError(f"Invalid native library {abi}/{library}")


def install_sample():
    # Each CI worker signs its debug APK with its own ephemeral key.
    try:
        adb("install", "-r", str(APK))
    except subprocess.CalledProcessError as error:
        message = (error.stderr or b"") + (error.stdout or b"")
        package = rb"(?<![\w.])" + re.escape(PACKAGE.encode()) + rb"(?![\w.])"
        if b"INSTALL_FAILED_UPDATE_INCOMPATIBLE" not in message or not re.search(package, message):
            raise
        adb("uninstall", PACKAGE)
        adb("install", str(APK))


def content(frame):
    width, height = frame.size
    # Exclude system bars and the navigation area.
    return frame.crop((width // 20, height // 10, 19 * width // 20, 9 * height // 10)).convert("L")


def has_text(frame):
    # A blank EGL buffer, launch background or an isolated spinner is not a form.
    width, height = frame.size
    sections = [
        frame.crop((0, row * height // 8, width, (row + 1) * height // 8))
        for row in range(8)
    ]
    visible = {index for index, section in enumerate(sections)
               if ImageStat.Stat(section).stddev[0] > 4}
    return len(visible) >= 3 and bool(visible - {2, 3, 4, 5})


def open_preferences(previous=None):
    adb("shell", "am", "start", "-W", "-f", "0x10200000", "-a", "android.intent.action.MAIN",
        "-c", "android.intent.category.LAUNCHER", "-n", COMPONENT)
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        time.sleep(0.5)
        focused = any(
            b"mCurrentFocus=" in line and PACKAGE.encode() in line
            for line in adb("shell", "dumpsys", "window").splitlines()
        )
        if not focused:
            continue
        frame = content(Image.open(BytesIO(adb("exec-out", "screencap", "-p"))))
        if not has_text(frame):
            continue
        if previous is not None:
            difference = ImageChops.difference(frame, previous)
            if frame.size != previous.size or ImageStat.Stat(difference).mean[0] > 3:
                continue
        return frame
    raise AssertionError("Preferences failed to focus and draw the expected form")


def verify_presentations(pid, minimum):
    if not pid.isdigit():
        raise AssertionError("The sample has no single application process")
    messages = adb("logcat", "-d", "--pid=" + pid.decode(), "-s", "CrownUIProbe:I", "-v", "raw")
    devices = re.findall(rb"^Gles: (.+)$", messages, re.M)
    if len(devices) < minimum:
        raise AssertionError("No first-frame report from a fresh EGL surface")
    if DEVICE and not all(re.search(rb"\bAdreno\b", name, re.I) for name in devices):
        raise AssertionError("The sample did not present on Adreno")
    print("CrownUI first-frame reports", devices)
    return len(devices)


def main():
    validate_device()
    assert_libraries(APK)
    install_sample()
    try:
        frame = open_preferences()
        pid = adb("shell", "pidof", PACKAGE).strip()
        before_home = verify_presentations(pid, 1)
        adb("shell", "input", "keyevent", "KEYCODE_HOME")
        time.sleep(2)
        open_preferences(frame)
        if not pid or pid != adb("shell", "pidof", PACKAGE).strip():
            raise AssertionError("The activity process restarted during resume")
        verify_presentations(pid, before_home + 1)
        print("Both ABIs packaged. Preferences drew before and after resume.")
    finally:
        adb("shell", "am", "force-stop", PACKAGE)


if __name__ == "__main__":
    main()
