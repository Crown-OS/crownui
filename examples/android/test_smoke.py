"""Offline checks of the CI device selection and rendering assertions."""

import subprocess
import unittest
from unittest.mock import call, patch

from PIL import Image, ImageDraw

import smoke_test as smoke


class SmokeTests(unittest.TestCase):
    def test_hardware_needs_an_app_report_from_each_surface(self):
        adreno = b"Gles: Adreno (TM) 740\n"
        with patch.object(smoke, "DEVICE", "enrolled"), patch.object(smoke, "adb") as adb:
            adb.return_value = adreno
            with self.assertRaises(AssertionError):
                smoke.verify_presentations(b"42", 2)
            adb.return_value += b"Gles: SwiftShader\n"
            with self.assertRaises(AssertionError):
                smoke.verify_presentations(b"42", 2)
            adb.return_value = adreno * 2
            before_home = smoke.verify_presentations(b"42", 1)
            with self.assertRaises(AssertionError):
                smoke.verify_presentations(b"42", before_home + 1)
            adb.return_value += adreno
            smoke.verify_presentations(b"42", before_home + 1)
            self.assertIn("--pid=42", adb.call_args.args)


    def validate(self, requested="", serial=b"fixture", emulator=False,
                 abi=b"arm64-v8a", graphics=b"GLES: Qualcomm, Adreno (TM) 740, OpenGL ES 3.2"):
        responses = {
            ("get-serialno",): serial,
            ("shell", "getprop", "ro.kernel.qemu"): b"",
            ("shell", "getprop", "ro.boot.qemu"): b"1" if emulator else b"0",
            ("shell", "getprop", "ro.product.cpu.abi"): abi,
            ("shell", "dumpsys", "SurfaceFlinger"): graphics,
        }

        def output(command, timeout, stderr):
            selector = ["-s", requested] if requested else ["-e"]
            self.assertEqual(command[:1 + len(selector)], ["adb", *selector])
            return responses[tuple(command[1 + len(selector):])]

        with patch.object(smoke, "DEVICE", requested), patch.object(
            smoke.subprocess, "check_output", side_effect=output
        ):
            smoke.validate_device()

    def test_emulator_is_default(self):
        self.validate(emulator=True)
        with self.assertRaises(RuntimeError):
            self.validate()

    def test_hardware_requires_matching_serial_abi_and_renderer(self):
        self.validate(requested="fixture")
        for invalid in (
            {"serial": b"unexpected"},
            {"emulator": True},
            {"abi": b"x86_64"},
            {"graphics": b"GLES: SwiftShader\nOther: Adreno"},
        ):
            with self.subTest(invalid=invalid), self.assertRaises(RuntimeError):
                self.validate(requested="fixture", **invalid)

    def test_debug_signing_key_change_reinstalls_only_the_smoke_package(self):
        mismatch = subprocess.CalledProcessError(
            1, "install",
            stderr=b"INSTALL_FAILED_UPDATE_INCOMPATIBLE: Package org.crownos.preferences.smoke signatures do not match",
        )
        with patch.object(smoke, "adb", side_effect=[mismatch, b"Success", b"Success"]) as adb:
            smoke.install_sample()
        self.assertEqual(adb.call_args_list, [
            call("install", "-r", str(smoke.APK)),
            call("uninstall", "org.crownos.preferences.smoke"),
            call("install", str(smoke.APK)),
        ])

    def test_unrelated_install_failures_do_not_uninstall_anything(self):
        for message in (b"INSTALL_FAILED_UPDATE_INCOMPATIBLE: Package org.crownos.preferences",
                        b"INSTALL_FAILED_UPDATE_INCOMPATIBLE: Package org.crownos.preferences.smoke.other",
                        b"INSTALL_FAILED_INSUFFICIENT_STORAGE"):
            failure = subprocess.CalledProcessError(1, "install", stderr=message)
            with patch.object(smoke, "adb", side_effect=failure) as adb:
                with self.assertRaises(subprocess.CalledProcessError):
                    smoke.install_sample()
                adb.assert_called_once_with("install", "-r", str(smoke.APK))

    def test_centered_spinner_is_rejected(self):
        frame = Image.new("RGB", (800, 1200), "white")
        ImageDraw.Draw(frame).ellipse((300, 500, 500, 700), outline="black", width=10)
        self.assertFalse(smoke.has_text(smoke.content(frame)))

    def test_blank_frames_are_rejected(self):
        frame = Image.new("RGB", (800, 1200), "white")
        self.assertFalse(smoke.has_text(smoke.content(frame)))
        draw = ImageDraw.Draw(frame)
        for y in [200, 500, 800]:
            draw.text((90, y), "CrownUI Preferences", font_size=22, fill="black")
        self.assertTrue(smoke.has_text(smoke.content(frame)))


if __name__ == "__main__":
    unittest.main()
