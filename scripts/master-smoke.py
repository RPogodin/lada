#!/usr/bin/env python3
"""Compare normalized PCM24 exports with a separately built libebur128."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def main():
    exe, reader = (str(Path(x).resolve()) for x in sys.argv[1:3])
    with tempfile.TemporaryDirectory(prefix="lada-master-") as directory:
        work = Path(directory)
        editor = [exe, "--workspace", work / "studio"]
        folder = work / "examples"
        subprocess.run(editor + ["examples", folder], check=True, stdout=subprocess.DEVNULL)
        song = folder / "Пока горит окно.lada"
        cases = [(song, -level, -1, cut) for level in [20, 14, 12, 10, 8] for cut in [0, 3, 6]]
        for number, project in enumerate(sorted(folder.glob("*.lada"))):
            if project != song:
                cases.append((project, -11.5, [-0.5, -2, -6][number % 3], (number % 3 + 1) * 2))
        assert len(cases) == 37
        errors = [0., 0.]
        hits = 0
        for i, (project, target, peak, cap) in enumerate(cases):
            wav = work / f"{i}.wav"
            command = editor + ["render", project, wav, "--lufs", str(target), "--peak", str(peak),
                                "--limit-db", str(cap)]
            summary = json.loads(subprocess.check_output(command))
            stats = summary["output"]
            reference = json.loads(subprocess.check_output([reader, wav]))
            assert summary["input"]["frames"] == stats["frames"] == reference["frames"]
            assert 0 <= summary["reduction_db"] <= cap
            assert reference["true_peak_dbtp"] <= peak
            assert stats["true_peak_dbtp"] <= peak
            for index, key in enumerate(["integrated_lufs", "true_peak_dbtp"]):
                errors[index] = max(errors[index], abs(reference[key] - stats[key]))
            if summary["reached"]:
                hits += 1
                assert abs(reference["integrated_lufs"] - target) < .105
            if project == song and target == -12:
                assert summary["reached"] == (cap > 0)
            print(project.name, (target, peak, cap), stats["integrated_lufs"],
                  stats["true_peak_dbtp"], summary["reduction_db"], flush=True)
            wav.unlink()
        assert 0 < hits < len(cases)
        assert errors[0] < .005 and errors[1] < .2, errors
        print(len(cases), "exports within peak ceiling,", hits, "at target, max errors LU, dBTP", errors)


if __name__ == "__main__":
    main()
