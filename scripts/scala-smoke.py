#!/usr/bin/env python3
"""Compare exported KBM frequencies against the external Surge implementation."""
from pathlib import Path
import json
import math
import subprocess
import sys
import tempfile


def main():
    program = Path(sys.argv[1]).resolve()
    check = Path(sys.argv[2]).resolve()
    count = 0
    worst = 0.0
    types = set()
    with tempfile.TemporaryDirectory(prefix="lada-tuning-") as directory:
        root = Path(directory)

        def run(*cmd):
            return subprocess.run([program, "--workspace", root/"session", *cmd],
                                  text=True, capture_output=True, check=True, timeout=30).stdout

        def frequencies(scl, kbm):
            # Parsing a 600-line SCL in the external reader can take over
            # ten seconds on a busy Mac. Check the same pitch tolerance.
            result = subprocess.run([check, scl, kbm], text=True, capture_output=True, timeout=60)
            assert result.returncode == 0, (scl, kbm, result.stderr)
            return list(map(float, result.stdout.split()))

        run("examples", root/"etudes")
        projects = sorted((root/"etudes").glob("*.lada"))
        for ix, (n, steps) in enumerate([
            (600, list(range(-3000, 2401, 7))),
            (159, [-765, -396, -203, -8, 29, 100, 549, 600]),
            (72, [i+72*j for j in range(-4, 4) for i in [0, 3, 10, 12, 21, 33, 41, 63]]),
            (53, list(range(-265, 213))),
            (24, [-120, 0, 96]), (31, [-33, 2, 20, 33, 45, 70]),
            (600, [11, 130, 312, 512, 530, 580]),
            (600, list(range(533, 2333, 16))),
        ]):
            p = json.loads(run("score"))["project"]
            p["edo"], p["scale"], p["reference_hz"] = n, [], 432.125 + ix
            p["tonic"], p["next_note"] = 0, len(steps) + 1
            p["tracks"] = p["tracks"][:1]
            p["tracks"][0]["notes"] = [
                dict(step=step, start=i*30, duration=25, id=i+1, velocity=93)
                for i, step in enumerate(steps)
            ]
            f = root / ("extra-" + str(ix) + ".lada")
            f.write_text(json.dumps(dict(project=p, pcm16_48k={})))
            projects.append(f)

        for ix, project in enumerate(projects):
            target = root/(str(ix)+".scala")
            run("render", project, target)
            data = json.loads((target/"mapping.json").read_text())
            n = data["edo"]
            p = json.loads(project.read_text())["project"]
            expected = {note["step"] for track in p["tracks"] for note in track["notes"]}
            seen = set()
            for item in data["maps"]:
                types.add(item["kind"])
                hz = frequencies(target/item["scl"], target/item["kbm"])
                for key in item["keys"]:
                    s = key["step"]
                    assert s in expected and s not in seen
                    seen.add(s)
                    want = p["reference_hz"] * 2.0 ** (s/n)
                    error = abs(1200*math.log2(hz[key["key"]]/want))
                    assert error < 1e-5, (project, n, item["kind"], key, hz[key["key"]], error)
                    worst = max(worst, error)
                    count += 1
            assert expected == seen
        run("export", root/"linear.scl")
        run("export", root/"linear.kbm")
        for key, f in enumerate(frequencies(root/"linear.scl", root/"linear.kbm")):
            error = abs(1200*math.log2(f/(440*2.0**((key-69)/19))))
            assert error < 1e-5
            worst = max(worst, error)
            count += 1
        assert types == {"linear", "classes", "absolute"}
        print(f"Surge SCL+KBM, {len(projects)} projects, {count} key pitches, max error {worst:.9g} cents")


if __name__ == "__main__":
    main()
