"""Cache the pinned Impeller archive before Cargo extracts it."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from zipfile import ZipFile


def fingerprint(stream):
    digest = hashlib.sha256()
    for block in iter(lambda: stream.read(1024 * 1024), b""):
        digest.update(block)
    return digest.hexdigest()


def fetch(target):
    architecture, _, system, *_ = target.split("-")
    arch = {"x86_64": "x64", "aarch64": "arm64"}[architecture]
    name = f"{system}_{arch}"
    pins = Path(__file__).with_name("impeller-0.4.3.sha256").read_text().splitlines()
    expected = {Path(path).parent.name: digest for digest, path in map(str.split, pins)}[name]
    directory = Path(os.environ.get("IMPELLER_CACHE_DIR", ".impeller_cache")) / name
    directory.mkdir(parents=True, exist_ok=True)
    archive = directory / "impeller_sdk.zip"
    if not archive.exists():
        url = f"https://github.com/coderedart/impellers/releases/download/a_0.5.15/{name}.zip"
        with tempfile.TemporaryDirectory(dir=directory) as scratch:
            download = Path(scratch) / archive.name
            subprocess.run(["curl", "-fLsS", "--retry", "3", "-o", download, url], check=True)
            with download.open("rb") as stream:
                if fingerprint(stream) != expected:
                    raise ValueError(f"Unexpected download for {target}")
            download.replace(archive)
    with archive.open("rb") as stream:
        if fingerprint(stream) != expected:
            raise ValueError(f"Unexpected SDK digest for {target}")
    if (directory / "lib").exists():
        with ZipFile(archive) as sdk:
            for item in sdk.namelist():
                if item.startswith("lib/") and not item.endswith("/"):
                    with sdk.open(item) as original, (directory / item).open("rb") as installed:
                        if fingerprint(original) != fingerprint(installed):
                            raise ValueError(f"Stale extracted library {item}")
    print(f"Verified {target} archive {expected}")


if __name__ == "__main__":
    for triple in sys.argv[1:]:
        fetch(triple)
