"""Run a test command in a private Crownpositor session on the current Wayland host."""
import os
from pathlib import Path
import subprocess
import shutil
import sys
import tempfile
import time


def run(command):
    host = Path(os.environ["XDG_RUNTIME_DIR"]) / os.environ["WAYLAND_DISPLAY"]
    if not host.is_socket():
        raise RuntimeError("The parent Wayland socket is unavailable")
    with tempfile.TemporaryDirectory(prefix="crownui-") as directory:
        root = Path(directory)
        config = root / "config"
        config.mkdir()
        env = dict(os.environ, XDG_RUNTIME_DIR=directory, CROWN_CONFIG_DIR=str(config))
        for key in ("WORKSPACE", "WAYLAND_SOCKET", "DISPLAY"):
            env.pop(key, None)
        server = dict(env, WAYLAND_DISPLAY=str(host), CROWN_BACKEND="winit", CROWN_NESTED_OUTPUTS="1")
        binary = shutil.which(env.get("CROWN_COMPOSITOR", "compositor"))
        if not binary:
            raise RuntimeError("Install Crownpositor or set CROWN_COMPOSITOR")
        # Do not run the desktop session programs from the default startup list.
        server["PATH"] = directory
        with subprocess.Popen([binary], env=server) as app:
            try:
                deadline = time.monotonic() + 20
                while not (root / "wayland-1").is_socket():
                    if app.poll() is not None or time.monotonic() > deadline:
                        raise RuntimeError("Nested Crownpositor failed to start")
                    time.sleep(0.05)
                child = dict(env, WAYLAND_DISPLAY="wayland-1")
                subprocess.run(command, env=child, check=True, timeout=180)
                if app.poll() is not None:
                    raise RuntimeError("Nested Crownpositor exited during the test")
            finally:
                app.terminate()
                try:
                    app.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    app.kill()


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("Usage: nested-test.py COMMAND [ARG ...]")
    run(sys.argv[1:])
