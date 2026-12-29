#!/usr/bin/env python3
"""Developer-only. Fetch individual CC0 notes, never songs or executable code.
The shipped manifest is locked. To refresh it with --plan, first save GitHub's
GET /repos/sgossner/VSCO-2-CE/git/trees/<commit>?recursive=1 as vsco-tree.json.
"""
import concurrent.futures
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / ".research"
MANIFEST = ROOT / "assets/acoustic/sources.json"
REV = "52ceb8232052f43e60090dbdccc6eff7d0252ac2"
URL = f"https://raw.githubusercontent.com/sgossner/VSCO-2-CE/{REV}/"

# The order fixes the public instrument IDs. GM program numbers are zero-based.
# Source folder, display name, search terms, GM, loop, maximum registers.
PATCHES = [
    ("Keys/Upright Nr1", "Пианино № 1", "keys upright piano клавиши фортепиано", 0, False, 14),
    ("Keys/Upright Piano", "Механическое пианино", "player piano upright клавиши фортепиано", 3, False, 12),
    ("Keys/Organ/Quiet", "Орган · тихий", "organ quiet soft клавиши", 19, True, 11),
    ("Keys/Organ/Loud", "Орган · открытый", "organ open loud клавиши", 19, True, 11),
    ("Strings/Harp", "Концертная арфа", "harp pluck strings щипок струны", 46, False, 12),
    ("Strings/Solo Contrabass/SusNV", "Контрабас · смычок", "double bass contrabass arco solo струны", 43, True, 9),
    ("Strings/Solo Contrabass/Pizz", "Контрабас · пиццикато", "double bass contrabass pizzicato solo щипок", 45, False, 9),
    ("Strings/Cello Section/susvib", "Виолончели · смычок", "cello vibrato ensemble strings струны", 42, True, 9),
    ("Strings/Cello Section/pizzT", "Виолончели · пиццикато", "cello pizzicato ensemble strings щипок", 45, False, 9),
    ("Strings/Viola Section/susvib", "Альты · ансамбль", "viola ensemble strings струны", 41, True, 9),
    ("Strings/Solo Violin/Arco Vib", "Скрипка · соло", "violin arco vibrato solo струны", 40, True, 11),
    ("Strings/Violin Section/susVib", "Скрипки · ансамбль", "violin strings section orchestra смычок струны", 48, True, 9),
    ("Brass/F Horn/sus", "Валторна", "french horn brass медные духовые", 60, True, 8),
    ("Brass/F Horn/mute", "Валторна · сурдина", "french horn mute brass медные духовые", 60, True, 8),
    ("Brass/Tenor Trombone/sus", "Тенор-тромбон", "tenor trombone brass медные духовые", 57, True, 9),
    ("Brass/Trumpet/sus", "Труба", "trumpet brass медные духовые", 56, True, 8),
    ("Brass/Trumpet/harmonM-sus", "Труба · Harmon", "trumpet harmon mute brass сурдина медные духовые", 59, True, 8),
    ("Brass/Trumpet/straightM-sus", "Труба · прямая сурдина", "trumpet straight mute brass медные духовые", 59, True, 8),
    ("Brass/Tuba/sus", "Туба", "tuba bass brass медные духовые", 58, True, 8),
    ("Woodwinds/Bassoon/sus", "Фагот", "bassoon reed woodwind деревянные духовые", 70, True, 9),
    ("Woodwinds/Clarinet/susLong", "Кларнет", "clarinet reed woodwind деревянные духовые", 71, True, 9),
    ("Woodwinds/Flute/susNV", "Флейта", "flute woodwind деревянные духовые", 73, True, 9),
    ("Woodwinds/Oboe/Sus", "Гобой", "oboe reed woodwind деревянные духовые", 68, True, 9),
    ("Woodwinds/Piccolo/Sus", "Флейта-пикколо", "piccolo flute woodwind деревянные духовые", 72, True, 5),
]


def number(folder, file):
    """Sort source notes without assuming a common octave numbering convention."""
    if folder.startswith("Keys/Organ/"):
        match = re.search(r"Man3(?:Open|Quiet)_(\d+)", file)
        return int(match[1]) if match else None
    if folder == "Keys/Upright Piano":
        return int(file[-7:-4]) if "dyn2" in file else None
    m = re.search(r"(?:^|_)([A-G])(#?)(-?\d)(?=_|\.)", file)
    if not m:
        return None
    return 12*int(m[3]) + "C D EF G A B".index(m[1]) + len(m[2])


def plan():
    tree = json.loads((WORK/"vsco-tree.json").read_text())
    assert tree["sha"] == REV and not tree["truncated"]
    programs = []
    for id_, (folder, name, tags, gm, loop, count) in enumerate(PATCHES, 1001):
        pool = {}
        for e in tree["tree"]:
            path = e["path"]
            if not path.endswith(".wav") or path.rsplit("/", 1)[0] != folder:
                continue
            file = path.rsplit("/", 1)[-1]
            note = number(folder, file)
            if note is None:
                continue
            pref = next((i for i, t in enumerate(("_mf_", "_v2", "_p.", "_v3", "_v1"))
                         if t in file), 6)
            info = {k:e[k] for k in ("path", "sha", "size")}
            pool.setdefault(note, []).append((pref, file, info))
        keys = sorted(pool)
        size = min(count, len(keys))
        assert size >= 4
        selected = [keys[round(i*(len(keys)-1)/(size-1))] for i in range(size)]
        if folder == "Brass/F Horn/sus":
            # The source jumps from C3 to D4. Keep both sides of that gap.
            selected = sorted(set(selected) | {36})
        files = [dict(min(pool[n])[-1], number=n) for n in selected]
        print(id_, name, len(files), selected)
        programs.append(dict(id=id_, name=name, tags=tags, gm=gm, looped=loop, files=files))
    print(sum(f["size"] for p in programs for f in p["files"]) / 1e6, "MB")
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)
    MANIFEST.write_text(json.dumps(dict(commit=REV, url=URL, programs=programs),
                                  indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def fetch(job):
    folder, file = job
    path = file["path"]
    if (path.rsplit("/", 1)[0] != folder or ".." in path or not path.endswith(".wav")
            or not re.fullmatch("[0-9a-f]{40}", file["sha"]) or not 44 < file["size"] < 32*1024**2):
        raise ValueError(path)
    target = WORK / "vsco-cache" / (file["sha"] + ".wav")
    if target.exists():
        data = target.read_bytes()
    else:
        args = ["/usr/bin/curl", "--proto", "=https", "--fail", "--silent",
                "--show-error", "--max-time", "75", "--max-filesize", str(file["size"])]
        # A fresh pipe for each attempt, so a partial response can't be
        # prepended to a successful retry. The alternate endpoint is GitHub's
        # raw blob API for the same object and pinned repository.
        first = subprocess.run(args + [URL + quote(path)], stdout=subprocess.PIPE)
        if first.returncode == 0:
            data = first.stdout
        else:
            blob = "https://api.github.com/repos/sgossner/VSCO-2-CE/git/blobs/" + file["sha"]
            data = subprocess.run(args + ["-H", "Accept: application/vnd.github.raw+json", blob],
                                  check=True, stdout=subprocess.PIPE).stdout
    git_id = hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
    if len(data) != file["size"] or git_id != file["sha"] or data[:4] != b"RIFF":
        raise ValueError("Unexpected content at " + path)
    if not target.exists():
        target.write_bytes(data)
    return path


def main():
    if sys.argv[1:] == ["--plan"]:
        return plan()
    if sys.argv[1:]:
        raise ValueError("use --plan, or no arguments to download the locked files")
    docs = json.loads(MANIFEST.read_text(encoding="utf-8"))
    assert docs["commit"] == REV and docs["url"] == URL
    (WORK/"vsco-cache").mkdir(parents=True, exist_ok=True)
    tasks = [(PATCHES[p["id"]-1001][0], f) for p in docs["programs"] for f in p["files"]]
    failed = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        results = [pool.submit(fetch, task) for task in tasks]
        for i, result in enumerate(results, 1):
            try:
                result.result()
                if i % 10 == 0 or i == len(tasks):
                    print(f"{i}/{len(tasks)}", flush=True)
            except Exception as e:
                failed.append(str(e))
    if failed:
        raise SystemExit("\n".join(failed))

if __name__ == "__main__":
    main()
