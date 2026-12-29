#!/usr/bin/env python3
"""Compare the meter to libebur128 using all bundled example projects."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

exe, reader = map(lambda x: str(Path(x).resolve()), sys.argv[1:3])
limits = dict(integrated_lufs=0.005, momentary_max_lufs=0.005,
              short_term_max_lufs=0.005, peak_dbfs=0.001, true_peak_dbtp=0.20)
worst = {k: 0. for k in limits}
with tempfile.TemporaryDirectory(prefix="lada-levels-") as directory:
    work = Path(directory)
    editor = [exe, "--workspace", work / "studio"]
    examples = work / "scores"
    subprocess.run(editor + ["examples", examples], check=True, stdout=subprocess.DEVNULL)
    projects = sorted(examples.glob("*.lada"))
    assert len(projects) == 23
    for i, project in enumerate(projects):
        wav = work / f"{i}.wav"
        stats = json.loads(subprocess.check_output(editor + ["levels", project]))
        subprocess.run(editor + ["render", project, wav], check=True, stdout=subprocess.DEVNULL)
        ref = json.loads(subprocess.check_output([reader, wav]))
        assert ref["frames"] == stats["frames"]
        print(project.name, stats["integrated_lufs"], "LUFS", stats["true_peak_dbtp"], "dBTP", flush=True)
        for k, tol in limits.items():
            error = abs(ref[k] - stats[k])
            worst[k] = max(error, worst[k])
            assert error < tol, (project, k, error, ref[k], stats[k])
    print("23 projects, maximum discrepancies", {k: round(v, 7) for k, v in worst.items()})
