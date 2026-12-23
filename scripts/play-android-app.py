#!/usr/bin/env python3
"""Installs an exported .apk on Android's emulator and sees that it plays.

Android's own tools can say an app is well made and it can still end before its
first frame. This starts it, looks for the project's files being read, taps the
screen, leaves for the home screen and comes back, and takes a picture.

    python3 scripts/play-android-app.py game.apk --shot game.png

Needs ANDROID_HOME with the command-line tools. The emulator and the phone it
runs are fetched into it. Without /dev/kvm it takes a quarter of an hour.
"""

import argparse
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

IMAGE = "system-images;android-34;default;x86_64"
PHONE = "sindri-phone"
# Wide, as most games are, and small, as a processor draws it.
SCREEN = {"hw.lcd.width": 1280, "hw.lcd.height": 640, "hw.lcd.density": 240, "hw.ramSize": 3072}
ACTIVITY = "android.app.NativeActivity"
BOOT_SECONDS = 1200
START_SECONDS = 240


def newest(folder: Path, name: str) -> Path:
    found = sorted(folder.glob(f"*/{name}"), key=lambda path: path.parts)
    if not found:
        sys.exit(f"no {name} under {folder}")
    return found[-1]


class Phone:
    def __init__(self, sdk: Path):
        self.adb_path = sdk / "platform-tools/adb"

    def adb(self, *words: str, check: bool = True) -> str:
        done = subprocess.run(
            [self.adb_path, *words], capture_output=True, text=True, errors="replace", check=False
        )
        if check and done.returncode != 0:
            sys.exit(f"adb {' '.join(words)}: {done.stdout}{done.stderr}")
        return done.stdout.strip()

    def wait(self, what: str, seconds: int, ready) -> None:
        until = time.monotonic() + seconds
        while not ready():
            if time.monotonic() > until:
                sys.exit(f"{what} did not happen in {seconds} s\n{self.log()}")
            time.sleep(2)

    def log(self) -> str:
        return self.adb("logcat", "-d", "-s", "sindri:V", "AndroidRuntime:E", check=False)

    def picture(self, path: Path) -> None:
        shot = subprocess.run(
            [self.adb_path, "exec-out", "screencap", "-p"], capture_output=True, check=True
        )
        path.write_bytes(shot.stdout)


def start_emulator(sdk: Path, phones: Path) -> subprocess.Popen:
    tools = newest(sdk / "cmdline-tools", "bin/sdkmanager").parent
    # Said outright, because the tools disagree about where phones are kept.
    environment = {
        **os.environ, "ANDROID_AVD_HOME": str(phones), "ANDROID_I_WANT_MY_TCG": "yes",
    }
    wanted = ["platform-tools", "emulator", IMAGE]
    subprocess.run(
        [tools / "sdkmanager", *wanted], input="y\n" * 20, text=True, check=True,
        stdout=subprocess.DEVNULL,
    )
    subprocess.run(
        [tools / "avdmanager", "create", "avd", "-n", PHONE, "-k", IMAGE, "--force"],
        input="no\n", text=True, check=True, stdout=subprocess.DEVNULL, env=environment,
    )
    with (phones / f"{PHONE}.avd/config.ini").open("a") as config:
        config.writelines(f"{name}={value}\n" for name, value in SCREEN.items())
    fast = os.access("/dev/kvm", os.R_OK | os.W_OK)
    print("emulator:", "with KVM" if fast else "without KVM, slowly", flush=True)
    return subprocess.Popen(
        [
            sdk / "emulator/emulator", "-avd", PHONE, "-no-window", "-no-audio",
            "-no-boot-anim", "-no-snapshot", "-no-metrics", "-gpu", "swiftshader_indirect",
            "-accel", "on" if fast else "off",
        ],
        env=environment,
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )


def play(phone: Phone, app: Path, package: str, shot: Path) -> None:
    activity = f"{package}/{ACTIVITY}"
    phone.adb("install", "-r", str(app))
    phone.adb("shell", "settings", "put", "secure", "immersive_mode_confirmations", "confirmed")
    phone.adb("shell", "settings", "put", "global", "hide_error_dialogs", "1")
    phone.adb("logcat", "-c")
    phone.adb("shell", "am", "start", "-W", "-n", activity)
    phone.wait(
        "reading the project", START_SECONDS, lambda: re.search(r"Loaded \d+ project", phone.log())
    )
    time.sleep(20)
    first = phone.adb("shell", "pidof", package, check=False)
    phone.adb("shell", "input", "tap", "640", "320")
    phone.adb("shell", "input", "keyevent", "KEYCODE_HOME")
    time.sleep(10)
    phone.adb("shell", "am", "start", "-W", "-n", activity)
    time.sleep(20)
    phone.picture(shot)
    log = phone.log()
    print(log)
    again = phone.adb("shell", "pidof", package, check=False)
    if not first or first != again or "panicked" in log:
        sys.exit(f"the game stopped: process {first or 'none'}, then {again or 'none'}")
    focus = phone.adb("shell", "dumpsys", "window")
    if not re.search(rf"mCurrentFocus=.*{re.escape(package)}", focus):
        sys.exit("something else has the screen")
    if shot.stat().st_size < 10_000:
        sys.exit(f"{shot} is one flat colour, or nearly")
    print(f"{package} plays; see {shot}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("app", type=Path)
    parser.add_argument("--shot", type=Path, required=True, help="where the picture goes")
    args = parser.parse_args()
    sdk = Path(os.environ["ANDROID_HOME"])
    read = subprocess.run(
        [newest(sdk / "build-tools", "aapt2"), "dump", "packagename", args.app],
        capture_output=True, text=True, check=True,
    )
    with tempfile.TemporaryDirectory(prefix="sindri-phones-") as phones:
        emulator = start_emulator(sdk, Path(phones))
        phone = Phone(sdk)
        try:
            phone.wait(
                "starting Android",
                BOOT_SECONDS,
                lambda: phone.adb("shell", "getprop", "sys.boot_completed", check=False) == "1",
            )
            play(phone, args.app, read.stdout.strip(), args.shot)
        finally:
            phone.adb("emu", "kill", check=False)
            try:
                emulator.wait(30)
            except subprocess.TimeoutExpired:
                emulator.kill()


if __name__ == "__main__":
    main()
