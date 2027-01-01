"""Bundle the self-contained instrument editor for a system WebView."""
from pathlib import Path
import sys

ui = Path(__file__).resolve().parents[1] / "ui"
kind = sys.argv[1]
if kind not in ("wave", "rift"):
    raise SystemExit("Expected wave or rift")


def inline(files):
    return "\n".join((ui / name).read_text(encoding="utf-8") for name in files)


styles = ["style.css", "studio.css", "wave.css"]
scripts = ["language.js", "primitives.js", "studio.js", "wave-desk.js", "wave-keys.js", "wave-library.js"]
if kind == "rift":
    styles += ["rift.css"]
    scripts += ["rift-stage.js", "rift-perform.js", "rift.js"]
else:
    scripts += ["wave-interval.js", "wave.js"]
styles += ["instrument.css"]
scripts += ["instrument-link.js", "instrument.js"]
html = inline(["instrument.html"])
html = html.replace("@KIND@", kind).replace("@NAME@", kind.title())
html = html.replace("/*STYLE*/", inline(styles))
lang = "window.LADA_EN=" + inline(["en.json"]) + ";\n"
html = html.replace("/*EDITOR*/", lang + inline(scripts))
Path(sys.argv[2]).write_text(html, encoding="utf-8")
