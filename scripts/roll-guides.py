"""Package the two plug-in guides and check their local references."""
from pathlib import Path
import re
import shutil
import sys


ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / 'docs'
GUIDES = ('FL-STUDIO.md', 'ru/FL-STUDIO.md', 'ROLL-QA.md', 'tunings.md', 'ru/tunings.md')
REPO = 'https://github.com/RPogodin/lada/blob/main/'
LINK = re.compile(r'\]\(([^#()\s]+)(?=[#)])')


def package(out):
    included = {DOCS / name for name in GUIDES}
    included.add(DOCS / 'edo-counts.csv')
    for name in GUIDES:
        source = DOCS / name

        def link(match):
            href = match[1]
            if '://' in href:
                return match[0]
            target = (source.parent / href).resolve()
            if not target.is_file() or ROOT not in target.parents:
                raise ValueError(f'Broken reference in {name} to {href}')
            if target.parent == DOCS / 'figures' and target.suffix == '.png':
                included.add(target)
            if target in included:
                return match[0]
            # The full editor and build manuals live in the repository.
            # Keep the fragment, including any localized heading.
            return '](' + REPO + target.relative_to(ROOT).as_posix()

        content = LINK.sub(link, source.read_text(encoding='utf-8'))
        dest = out / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(content, encoding='utf-8')
    for source in sorted(included):
        if source.suffix != '.md':
            dest = out / source.relative_to(DOCS)
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, dest)


if __name__ == '__main__':
    package(Path(sys.argv[1]))
