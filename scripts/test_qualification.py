"""Regression tests for the evidence required before a release."""
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
import os
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile


def load(name):
    spec = spec_from_file_location(name, Path(__file__).with_name(name + ".py"))
    module = module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


gpu = load("gpu-test")
sdk = load("verify-sdk")


class QualificationTests(unittest.TestCase):
    output = "CrownUI presented via Gles on ANGLE (Qualcomm, Adreno X1)\nCrownUI completed 60 animation callbacks\n"

    def test_device_and_backend_are_both_required(self):
        gpu.verify(self.output, "Gles", "adreno")
        for api, adapter in [("Metal", "Adreno"), ("Gles", "Apple"), ("Gles", "")]:
            with self.assertRaises(ValueError):
                gpu.verify(self.output, api, adapter)

    def test_a_callback_or_presentation_alone_is_insufficient(self):
        for line in self.output.splitlines():
            with self.assertRaises(ValueError):
                gpu.verify(line, "Gles", "Adreno")

    def test_corrupt_archive_and_stale_library_are_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            target = root / "linux_x64"
            target.mkdir()
            archive = target / "impeller_sdk.zip"
            with ZipFile(archive, "w") as fixture:
                fixture.writestr("lib/libimpeller.so", b"known library")
            with archive.open("rb") as stream:
                digest = sdk.fingerprint(stream)
            (root / "impeller-0.4.3.sha256").write_text(f"{digest}  linux_x64/impeller_sdk.zip")
            with patch.dict(os.environ, IMPELLER_CACHE_DIR=directory), patch.object(sdk, "__file__", str(root / "verify-sdk.py")):
                triple = "x86_64-unknown-linux-gnu"
                sdk.fetch(triple)
                (target / "lib").mkdir()
                (target / "lib/libimpeller.so").write_bytes(b"old")
                with self.assertRaisesRegex(ValueError, "Stale"):
                    sdk.fetch(triple)
                archive.write_bytes(b"partial download")
                with self.assertRaisesRegex(ValueError, "digest"):
                    sdk.fetch(triple)


if __name__ == "__main__":
    unittest.main()
