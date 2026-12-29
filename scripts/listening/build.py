#!/usr/bin/env python3
"""Make a single offline listening edition from Lada's own editable examples."""
import base64
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent


def encoded(path):
    return base64.b64encode(path.read_bytes()).decode('ascii')


def twelve(archive):
    # Same base-pitch rounding as edit::retune(false). All curves are retained.
    project = archive['project']
    edo = project['edo']

    def nearest(x):
        return math.trunc(x) + (1 if x >= 0 else -1) * int(abs(x) % 1 >= 0.5)

    for track in project['tracks']:
        for note in track['notes']:
            base = 1200.0 * note['step'] / edo + note.get('fine', 0)
            note['step'] = min(48, max(-60, nearest(base * 12.0 / 1200.0)))
            note['fine'] = 0.0
    project['edo'] = 12
    project['tonic'] = nearest(project['tonic'] * 12.0 / edo) % 12
    project['scale'] = sorted({nearest(s * 12.0 / edo) % 12 for s in project['scale']})
    return archive


def build(executable, target):
    os.environ['LADA_LANG'] = 'en'
    target.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='lada-listen-') as name:
        work = Path(name)
        editor = [executable, '--workspace', work / 'studio']
        subprocess.run(editor + ['examples', work / 'scores'], check=True, stdout=subprocess.DEVNULL)
        scores = work / 'scores'
        projects = [scores / 'While the Window Glows.lada'] + sorted(scores.glob('[0-9]* EDO*.lada'))
        if len(projects) != 21:
            raise RuntimeError('Expected the showcase and 20 studies')
        for index, file in enumerate(projects):
            path = target / ('%02d.json' % index)
            parts = []
            grid = json.loads(file.read_text(encoding='utf-8'))
            reference = work / 'reference.lada'
            reference.write_text(json.dumps(twelve(grid)), encoding='utf-8')
            for n, source in enumerate((file, reference)):
                key = str(index) + '-' + str(n)
                pcm, aac = work / (key + '.wav'), work / (key + '.m4a')
                region = ['--loop'] if index else []
                args = editor + ['render', source, pcm] + region + ['--lufs', '-16', '--peak', '-1.5']
                levels = json.loads(subprocess.run(args, check=True, stdout=subprocess.PIPE).stdout)['output']
                subprocess.run(['afconvert', '-f', 'm4af', '-d', 'aac', '-b', '192000', '-q', '127',
                                pcm, aac], check=True)
                parts.append(dict(audio=encoded(aac), lufs=levels['integrated_lufs'], frames=levels['frames']))
            if parts[0]['frames'] != parts[1]['frames']:
                raise RuntimeError('Unaligned render')
            item = dict(score=encoded(file), pair=parts)
            path.write_text(json.dumps(item, separators=(',', ':')), encoding='ascii')
            print(index, file.name, parts[0]['frames'], *(p['lufs'] for p in parts), flush=True)


def pack(target, output):
    items = [json.loads((target / ('%02d.json' % i)).read_text(encoding='ascii')) for i in range(21)]
    html = (HERE / 'page.html').read_text(encoding='utf-8')
    for key, path in [('STYLE', 'page.css'), ('PLAYER', 'player.js')]:
        html = html.replace('<!--' + key + '-->', (HERE / path).read_text(encoding='utf-8'))
    # Only base64 strings and numbers from our own examples are embedded.
    html = html.replace('<!--SCORES-->', json.dumps(items, separators=(',', ':')).replace('<', '\\u003c'))
    output.parent.mkdir(exist_ok=True, parents=True)
    output.write_text(html, encoding='utf-8')
    print(output, output.stat().st_size)


if __name__ == '__main__':
    folder = Path(sys.argv[2]).resolve()
    if sys.argv[1] != '--pack':
        build(Path(sys.argv[1]).resolve(), folder)
    if len(sys.argv) > 3:
        pack(folder, Path(sys.argv[3]).resolve())
