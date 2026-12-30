"""Qualify a packaged CrownUI app on an enrolled desktop runner."""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys


def verify(output, api, expected):
    if not expected.strip():
        raise ValueError("Set CROWNUI_TEST_GPU to the adapter name on this runner")
    devices = re.findall(r"^CrownUI presented via (\w+) on (.+)$", output, re.MULTILINE)
    if not any(backend == api and expected.casefold() in name.casefold() for backend, name in devices):
        raise ValueError(f"No presentation on {api} with {expected}, got {devices}")
    if "CrownUI completed 60 animation callbacks" not in output:
        raise ValueError("The application did not finish its animation")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("target")
    parser.add_argument("api", choices=["Vulkan", "Gles", "Metal"])
    parser.add_argument("--binary", type=Path)
    args = parser.parse_args()
    if f"host: {args.target}" not in subprocess.check_output(["rustc", "-vV"], text=True).splitlines():
        raise RuntimeError("Install the native Rust toolchain for this runner")
    expected = os.environ["CROWNUI_TEST_GPU"].strip()
    if not expected:
        raise ValueError("The runner has no expected adapter name")
    if sys.platform == "linux":
        if not os.environ.get("WAYLAND_DISPLAY") or not shutil.which(os.environ.get("CROWN_COMPOSITOR", "compositor")):
            raise RuntimeError("The Linux GPU runner needs Wayland and Crownpositor")
    if sys.platform == "win32" and not Path(os.environ["CROWNUI_ANGLE_DIR"]).is_dir():
        raise RuntimeError("Install the target ANGLE binaries on this runner")
    binary = args.binary
    env = dict(os.environ, CROWNUI_REQUIRE_GPU="1", CROWNUI_RENDERER=args.api.lower())
    if binary is None:
        cache = Path(".impeller_cache").resolve()
        env["IMPELLER_CACHE_DIR"] = str(cache)
        subprocess.run([sys.executable, "scripts/verify-sdk.py", args.target], env=env, check=True)
        destination = Path("target/qualification").resolve()
        subprocess.run(["cargo", "build", "--manifest-path", "candidate/crownui/Cargo.toml",
                        "--example", "platform_probe", "--target-dir", destination], env=env, check=True)
        binary = destination / "debug/examples/platform_probe"
        arch = "arm64" if args.target.startswith("aarch64") else "x64"
        system = args.target.split("-")[2]
        libraries = cache / f"{system}_{arch}/lib"
        if system == "windows":
            binary = binary.with_suffix(".exe")
            shutil.copy2(libraries / "impeller.dll", binary.parent)
            for name in ("libEGL.dll", "libGLESv2.dll"):
                shutil.copy2(Path(env["CROWNUI_ANGLE_DIR"]) / name, binary.parent)
        else:
            key = "DYLD_LIBRARY_PATH" if system == "darwin" else "LD_LIBRARY_PATH"
            env[key] = str(libraries) + os.pathsep + env.get(key, "")
    command = [str(binary.resolve())]
    if sys.platform == "linux":
        command = [sys.executable, "scripts/nested-test.py", *command]
    try:
        process = subprocess.run(command, env=env, capture_output=True, text=True, timeout=220)
    except subprocess.TimeoutExpired as error:
        print(error.stderr, file=sys.stderr)
        raise
    print(process.stderr, file=sys.stderr)
    process.check_returncode()
    verify(process.stderr, args.api, expected)


if __name__ == "__main__":
    main()
