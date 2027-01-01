"""Exercise the packaged macOS track host in a disposable workspace."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import wave


def run_test(exe, mode, language, images, reopen=None):
    with tempfile.TemporaryDirectory(prefix="lada-rack-test-") as directory:
        root = Path(directory).resolve()
        image = root / "main.png"
        session = root / "session"
        if reopen:
            request = json.dumps(dict(id=1, method="finderOpen", path=str(reopen), args={}))
            reply = subprocess.run(
                [exe, "--workspace", session, "ui-stdio"],
                input=request + "\n", text=True, capture_output=True, check=True, timeout=60,
            )
            assert "error" not in json.loads(reply.stdout)
            before = (session / "active.json").read_bytes()
        proc = subprocess.run(
            [exe, "gui", "--workspace", session],
            env=dict(os.environ, LADA_LANG=language, LADA_SMOKE_PNG=str(image), LADA_SMOKE_TRACK="resume" if reopen else mode),
            capture_output=True,
            text=True,
            timeout=140,
        )
        print(proc.stderr[-1400:])
        proc.check_returncode()
        assert image.stat().st_size > 10000
        assert "AudioQueue 0" in proc.stderr
        if images and not reopen and (root / "rack.png").exists():
            images.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(root / "rack.png", images / f"rack-{mode}-{language}.png")
        bundle = json.loads((root / "test.lada").read_text())
        first = bundle["project"]["tracks"][0]
        slot = first["external"]
        assert slot["id"].startswith("v3-" if mode in ("vst","wave","rift") else "au-")
        if mode in ("wave","rift"):
            assert slot["id"].startswith(f"v3-music.lada.{mode}.vst3/")
            assert slot["channels"] == 16
        assert slot["data"] and "live" not in slot and "wave" not in first
        assert bundle["project"]["tracks"][1]["wave"]
        saved = json.loads((session / "active.json").read_text())["project"]["tracks"][0]["external"]
        # Some instruments include a timestamp in each state snapshot.
        assert slot["preset"] == saved["preset"] and slot["name"] == saved["name"]
        assert saved["data"]
        with wave.open(str(root / "test.wav")) as audio:
            assert audio.getnchannels() == 2 and audio.getsampwidth() == 3
            assert audio.getframerate() == 48000 and audio.getnframes() > 90000
            samples = audio.readframes(audio.getnframes())
            peak = max(abs(int.from_bytes(samples[i:i+3], "little", signed=True)) for i in range(0, len(samples), 3))
            assert 100 < peak < 2 ** 23
        if reopen and mode in ("wave", "rift"):
            with wave.open(str(reopen.with_suffix(".wav"))) as original:
                prior = original.readframes(original.getnframes())
            assert prior == samples, f"{mode} changed the 24-bit bounce after reconnect"
            print(f"{mode} • identical PCM on reconnect ({len(samples)//6} frames)")
        label = "reconnected" if reopen else "saved"
        print(f"{mode} / {language} • {slot['name']} • {label} patch and PCM24 bounce • peak {peak/2**23:.5f}")
        if reopen:
            assert before == (session / "active.json").read_bytes(), "Reconnecting changed the score"
        else:
            run_test(exe, mode, language, images, root / "test.lada")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    parser.add_argument("mode", choices=["dls","vst","au","wave","rift"])
    parser.add_argument("--lang", choices=["en","ru"], default="en")
    parser.add_argument("--images", type=Path)
    args = parser.parse_args()
    run_test(args.app.resolve() / "Contents/MacOS/edo", args.mode, args.lang, args.images)
