#!/usr/bin/env python3
"""Compare exports against Surge, and optionally the AnaMark TUN reader."""
from pathlib import Path
import json
import math
import subprocess
import sys
import tempfile


def main():
    program = Path(sys.argv[1]).resolve()
    check = Path(sys.argv[2]).resolve()
    ana = Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else None
    tun_count = 0
    tun_worst = 0.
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

        def tun_frequencies(path):
            output = subprocess.check_output([ana, path], text=True, timeout=10)
            hz = list(map(float, output.split()))
            assert len(hz) == 128 and all(x > 0 and math.isfinite(x) for x in hz)
            return hz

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
                alt = tun_frequencies(target/item["tun"]) if ana else None
                for key in item["keys"]:
                    s = key["step"]
                    assert s in expected and s not in seen
                    seen.add(s)
                    want = p["reference_hz"] * 2.0 ** (s/n)
                    error = abs(1200*math.log2(hz[key["key"]]/want))
                    assert error < 1e-5, (project, n, item["kind"], key, hz[key["key"]], error)
                    worst = max(worst, error)
                    count += 1
                    if alt is not None:
                        difference = abs(1200 * math.log2(alt[key["key"]] / want))
                        assert difference < 1e-6, (project, n, item["kind"], key, difference)
                        tun_worst = max(tun_worst, difference)
                        tun_count += 1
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
        if ana:
            p = json.loads(run("score"))["project"]
            steps = [0, 0, 7, 7, 10, 10, 10, 14, 14, 20, 20, 20]
            for base, tonic in [(380, 0), (432.125, 6), (440, 0), (500, 23)]:
                p.update(edo=24, reference_hz=base, tonic=tonic, scale=sorted(set(steps)))
                project = root / f"keys-{base}.lada"
                project.write_text(json.dumps(dict(project=p, pcm16_48k={})))
                output = project.with_suffix(".tun")
                run("render", project, output)
                for k, freq in enumerate(tun_frequencies(output)):
                    step = tonic + steps[k % 12] + 24 * (k // 12 - 6)
                    want = base * 2.0 ** (step / 24)
                    error = abs(1200 * math.log2(freq / want))
                    assert error < 1e-6, (base, k, freq, want)
                    tun_worst = max(tun_worst, error)
                    tun_count += 1
            print(f"AnaMark TUN, {tun_count} key pitches, max error {tun_worst:.9g} cents")


if __name__ == "__main__":
    main()
