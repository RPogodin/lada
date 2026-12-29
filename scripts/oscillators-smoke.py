#!/usr/bin/env python3
"""Compare PCM24 output with an earlier renderer in disposable workspaces."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def fixture(p, edo, shift):
    p.update(edo=edo, reference_hz=448.0, bpm=186.0, bars=2, loop_end=7680,
             markers=[], scale=[], tonic=0, next_note=1, next_track=21)
    first, p["tracks"] = p["tracks"][0], []
    for i in range(20):
        voice = 1 + 50 * i + (i * 13 + edo) % 50
        tone = dict(brightness=(11 * i % 200)-100, width=[0, 100, 200][i % 3],
                    vibrato=0 if i % 3 == 0 else 200, partial_tuning=shift)
        row = dict(first, id=i+1, instrument=voice, notes=[], tone=tone, gain=.35)
        for k, register in enumerate([-3, -1, 0, 1, 2, 3]):
            t = k * 1100 + 34 * i
            sign = 1 if k % 2 == 0 else -1
            row["notes"].append(dict(id=p["next_note"], step=register*edo + (i*3 % edo),
                                     fine=(i-10)*.91, velocity=70+i*3, start=t, duration=1300,
                                     bend=[dict(at=.2, cents=sign*8.15), dict(at=.85, cents=-sign*293.)],
                                     modulation=dict(pressure=[dict(at=.72, value=109.)],
                                                     slide=[dict(at=.31, value=9.)])))
            p["next_note"] += 1
        p["tracks"].append(row)


def main():
    before, after = [Path(s).resolve() for s in sys.argv[1:]]
    with tempfile.TemporaryDirectory(prefix="lada-oscillators-") as directory:
        root = Path(directory)
        subprocess.run([before, "--workspace", root, "score"], check=True, stdout=subprocess.DEVNULL)
        state = root / "active.json"
        doc = json.loads(state.read_bytes())
        frames = 0
        for edo in [2, 13, 19, 31, 159, 600]:
            for shift in [0, 42, 100]:
                fixture(doc["project"], edo, shift)
                state.write_text(json.dumps(doc), encoding="utf-8")
                files = []
                for i, binary in enumerate([before, after]):
                    path = root / f"{edo}-{shift}-{i}.wav"
                    subprocess.run([binary, "--workspace", root, "export", path], check=True,
                                   stdout=subprocess.DEVNULL)
                    files.append(path.read_bytes())
                assert files[0] == files[1], (edo, shift)
                frames += (len(files[0]) - 44) // 6
        print(f"Identical PCM24 over {frames} stereo frames, 6 grids x 3 partial shifts x 20 families")


if __name__ == "__main__":
    main()
