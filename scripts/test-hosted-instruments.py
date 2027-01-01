#!/usr/bin/env python3
"""Load both instrument bundles from a private test home through the real Roll catalog."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", type=Path, help="Also test the standalone app, WAV and .lada recall")
    parser.add_argument("--lang", default="en", choices=["en", "ru"])
    args = parser.parse_args()
    scratch = ROOT / "target" / "synth-test"
    scratch.mkdir(parents=True, exist_ok=True)
    source = Path(os.environ.get("INSTRUMENT_BUILD", ROOT / "target" / "instruments")).resolve()
    with tempfile.TemporaryDirectory(dir=scratch, prefix="host-") as home:
        env = dict(os.environ, HOME=home, CFFIXED_USER_HOME=home, LADA_LANG=args.lang)
        directory = Path(home) / "Library" / "Audio" / "Plug-Ins" / "VST3"
        directory.mkdir(parents=True)
        for name in ("Rift", "Wave"):
            # Distinct filenames prevent a global installation from
            # shadowing the exact build under test. Keep its signature.
            src = source / f"Lada {name}.vst3"
            dst = directory / f"Lada {name} QA.vst3"
            subprocess.run(["ditto", src, dst], check=True)
            subprocess.run(["codesign", "--strict", "--verify", dst], check=True)
        for task in ("track-rift-vst", "track-wave-vst"):
            subprocess.run([ROOT / "scripts" / "test-roll-host.sh", task],
                           cwd=ROOT, env=env, check=True)
            captures = ROOT / "target" / "roll-test"
            stereo = []
            for side in ("", "-right"):
                first = (captures / f"{task}{side}.f32").read_bytes()
                second = (captures / f"{task}-loaded{side}.f32").read_bytes()
                if not (first == second and len(first) == 97000 * 4 and any(first)):
                    raise AssertionError(f"{task} recall changed the audio on {side or 'left'}")
                stereo.append(first)
            if stereo[0] == stereo[1]:
                raise AssertionError(f"{task} lost the stereo pan curve")
            print(f"{task} • restored 97,000 identical stereo frames")
        if args.app:
            for name in ("rift", "wave"):
                subprocess.run([sys.executable, "-I", ROOT / "scripts" / "qa-track-mac.py",
                                args.app.resolve(), name, "--lang", args.lang, "--images", scratch],
                               cwd=ROOT, env=env, check=True)


if __name__ == "__main__":
    main()
