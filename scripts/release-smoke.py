#!/usr/bin/env python3
"""Verify a release against its own examples, MCP modes, audio and offline files."""
import base64
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import wave
import zipfile


def check_comparisons(executable, scores):
    """Use the actual desktop file handler and MCP editor to check the B renders."""
    convert = runpy.run_path(str(Path(__file__).parent / 'listening' / 'build.py'))['twelve']
    notes, changed = 0, 0

    def call(args, inputs):
        body = b''.join(json.dumps(obj).encode() + b'\n' for obj in inputs)
        result = subprocess.run(args, input=body, stdout=subprocess.PIPE, timeout=60, check=True)
        records = [json.loads(line) for line in result.stdout.splitlines()]
        for row in records:
            assert 'error' not in row, str(row.get('error'))[:120]
            assert not row.get('result', {}).get('isError'), str(row)[:200]
        return records

    with tempfile.TemporaryDirectory(prefix='lada-comparison-') as name:
        for i, blob in enumerate(scores):
            folder = Path(name) / str(i)
            path = Path(name) / ('Фраза %02d.lada' % i)
            path.write_bytes(blob)
            args = [executable, '--workspace', folder]
            call(args + ['ui-stdio'], [dict(method='finderOpen', path=str(path), id=1, args={})])
            before = json.loads((folder / 'active.json').read_bytes())
            assert before['project'] == json.loads(blob)['project'], i
            revision = before['revision']
            initialize = {'jsonrpc': '2.0', 'id': 1, 'method': 'initialize', 'params': {
                'protocolVersion': '2025-11-25', 'clientInfo': {'name': 'Lada QA', 'version': '1'},
                'capabilities': {}}}
            action = {'jsonrpc': '2.0', 'id': 2, 'method': 'tools/call', 'params': {
                'name': 'edit', 'arguments': {'revision': revision, 'edits': [
                    {'op': 'settings', 'edo': 12, 'keep_pitch': False}]}}}
            answer = call(args + ['mcp'], [initialize, {
                'jsonrpc': '2.0', 'method': 'notifications/initialized'}, action])
            assert len(answer) == 2
            after = json.loads((folder / 'active.json').read_bytes())
            assert after['revision'] == revision + 1
            assert after['project'] == convert(json.loads(blob))['project'], i
            for a, b in zip(before['project']['tracks'], after['project']['tracks']):
                for x, y in zip(a['notes'], b['notes']):
                    notes += 1
                    cents = x['step'] * 1200 / before['project']['edo'] + x.get('fine', 0)
                    changed += abs(cents - 100 * y['step']) > 1e-6
    print('Desktop open and MCP retuning to 12 EDO match all B versions.', notes, 'notes,', changed, 'moved.')


def pitch(note, edo, position):
    """Interpolate independently at an arbitrary point in a note."""
    at, bend = 0, 0
    for point in note.get('bend', []):
        if point['at'] > position:
            bend += (point['cents'] - bend) * (position - at) / (point['at'] - at)
            break
        at, bend = point['at'], point['cents']
    return 1200 * note['step'] / edo + note.get('fine', 0) + bend


def midi_errors(p, q):
    """Match by timing and onset, even when SMF 0 has regrouped the tracks."""
    def order(n):
        return n['start'], n['duration'], n['velocity'], pitch(n, p['edo'], 0)

    def notes(project):
        return sorted([n for t in project['tracks'] for n in t['notes']], key=order)

    a, b = notes(p), notes(q)
    assert p['edo'] == q['edo'] and p['reference_hz'] == q['reference_hz']
    assert len(a) == len(b)
    for u, v in zip(a, b):
        assert order(u)[:3] == order(v)[:3]
        # Two piecewise linear bends differ most at a boundary of a segment.
        ticks = {0, u['duration'] - 1}
        for bend in u.get('bend', []) + v.get('bend', []):
            key = int(bend['at'] * u['duration'])
            ticks.update((key, key + 1))
        for tick in ticks:
            if tick < u['duration']:
                pos = tick / u['duration']
                yield tick, abs(pitch(u, p['edo'], pos) - pitch(v, q['edo'], pos))


def check(executable, dist):
    def run(*cmd):
        return subprocess.run(cmd, check=True, stdout=subprocess.PIPE, timeout=180).stdout

    os.environ['LADA_LANG'] = 'en'
    app = dist / 'Lada.app'
    run('codesign', '--verify', '--strict', app)
    run('lipo', executable, '-verify_arch', 'x86_64', 'arm64')
    bank = app / 'Contents' / 'Resources' / 'assets' / 'acoustic'
    subprocess.run(['shasum', '-a', '256', '-c', 'SHA256SUMS'], cwd=bank, check=True)
    for name in ['Lada-macOS.zip', 'Lada-examples.zip']:
        with zipfile.ZipFile(dist / name) as archive:
            assert archive.testzip() is None, name
    with zipfile.ZipFile(dist / 'Lada-macOS.zip') as archive:
        assert archive.read('Lada.app/Contents/MacOS/edo') == executable.read_bytes()
        assert archive.read('Lada.app/Contents/Resources/docs/START.md') == (dist / 'Lada-Start.md').read_bytes()
        assert archive.read('Lada.app/Contents/Resources/docs/TEST_REPORT.md') == (dist / 'Lada-QA.md').read_bytes()
        assert archive.read('Lada.app/Contents/Resources/scripts/sound-duplex.py') == Path('scripts/sound-duplex.py').read_bytes()

    assert run(executable, 'guide') == (dist / 'Lada-guide.html').read_bytes()
    for name, args, count in [
        ('lada.mcp.json', [], 31),
        ('lada-review.mcp.json', ['--review-only'], 24),
        ('lada-wave.mcp.json', ['--wave'], 12),
        ('lada-wave-review.mcp.json', ['--wave', '--review-only'], 10),
        ('lada-rift.mcp.json', ['--rift'], 13),
        ('lada-rift-review.mcp.json', ['--rift', '--review-only'], 11),
        ('lada-vst.mcp.json', ['--vst'], 7),
    ]:
        key = next(('lada-' + k for k in ('wave', 'rift', 'vst') if '--' + k in args), 'lada')
        mcp = json.loads((dist / name).read_bytes())['mcpServers'][key]
        assert mcp['args'] == ['mcp'] + args
        assert Path(mcp['command']).read_bytes() == executable.read_bytes()
        tools = json.loads(run(executable, 'tools', *args))
        assert len({t['name'] for t in tools}) == len(tools) == count
        print(name, count, 'MCP tools')

    with zipfile.ZipFile(dist / 'Lada-examples.zip') as archive:
        projects = [archive.read(f) for f in archive.namelist() if f.endswith('.lada') and not f.startswith('__MACOSX')]
    assert len(set(projects)) == len(projects) == 24
    rift = next(p for item in projects if (p := json.loads(item)['project'])['title'] == 'Radio Shadow')
    assert rift['edo'] == 24 and len(rift['tracks']) == 6 and all(t.get('rift') for t in rift['tracks'])
    showpiece = (dist / 'Lada-31EDO.lada').read_bytes()
    assert showpiece in projects
    listen = (dist / 'Lada-listen.html').read_text(encoding='utf-8')
    data = json.loads(listen.split('<script type="application/json" id="data">', 1)[1].split('</script>', 1)[0])
    scores = [base64.b64decode(item['score'], validate=True) for item in data]
    assert len(scores) == len(set(scores)) == 21 and set(scores).issubset(set(projects))
    assert scores[0] == showpiece
    assert len({json.loads(s)['project']['edo'] for s in scores[1:]}) == 20
    for item in data:
        assert len(item['pair']) == 2 and item['pair'][0]['frames'] == item['pair'][1]['frames']
        for rendition in item['pair']:
            assert b'ftyp' in base64.b64decode(rendition['audio'], validate=True)[:32]
    print('21 downloadable projects identical to the examples, 42 recordings')
    check_comparisons(executable, scores)

    with tempfile.TemporaryDirectory(prefix='lada-release-') as name:
        work = Path(name)
        editor = [executable, '--workspace', work / 'Сессия автора']

        def ui(method, path, **options):
            payload = dict(id=1, method=method, path=str(path), args=options)
            result = subprocess.run(editor + ['ui-stdio'], input=json.dumps(payload).encode() + b'\n',
                                    stdout=subprocess.PIPE, timeout=60, check=True)
            reply = json.loads(result.stdout)
            assert 'error' not in reply, reply.get('error')
            return reply['value']

        midi, total, ticks, onset, worst = 0, 0, 0, 0., 0.
        for i, contents in enumerate(projects):
            p = json.loads(contents)['project']
            total += sum(len(t['notes']) for t in p['tracks'])
            src = work / ('Проект %02d.lada' % i)
            src.write_bytes(contents)
            current = ui('finderOpen', src)
            # Compare saved JSON with saved JSON. UI responses widen f32
            # faders to JS numbers, which changes their printed decimals.
            saved = json.loads((work / 'Сессия автора' / 'active.json').read_bytes())
            assert saved['revision'] == current['revision'] and saved['project'] == p
            for ext, kind in [('.mid', 0), ('.midi', 1)]:
                target = src.with_suffix(ext)
                run(*editor, 'render', src, target)
                raw = target.read_bytes()
                assert raw[:4] == b'MThd' and int.from_bytes(raw[8:10], 'big') == kind
                assert len(raw) > 42 and raw[14:18] == b'MTrk'
                imported = ui('midiImport', target, keep=True, revision=current['revision'])
                assert all(imported['report'][key] == 0 for key in ('unclosed', 'skipped_drums', 'out_of_range'))
                current = imported['state']
                for tick, drift in midi_errors(p, current['p']):
                    ticks += 1
                    if tick == 0:
                        onset = max(onset, drift)
                    worst = max(worst, drift)
                midi += 1
        print(len(projects), 'projects;', total, 'notes;', midi, 'type 0/1 MIDI round trips')
        print(ticks, 'critical ticks, largest pitch errors at onset and throughout (cents)', onset, worst)
        assert onset < .25 and worst < 1.
        master = json.loads((dist / 'Lada-31EDO-levels.json').read_bytes())
        assert master['reached'] and master['reduction_db'] == 0
        assert abs(master['output']['integrated_lufs'] + 14) < 0.01
        assert master['output']['true_peak_dbtp'] <= -1
        for filename in ['Lada-19EDO.wav', 'Lada-Acoustic.wav', 'Lada-31EDO.wav', 'Lada-31EDO-master.wav']:
            with wave.open(str(dist / filename), 'rb') as wav:
                assert wav.getframerate() == 48000 and wav.getsampwidth() == 3 and wav.getnchannels() == 2
                frames = wav.getnframes()
                assert frames > 480000
                if '31EDO' in filename:
                    assert frames == master['output']['frames']
                assert len(wav.readframes(frames)) == frames * 6
                print(filename, frames, 'frames')
    print('Release OK')


if __name__ == '__main__':
    folder = Path(os.environ.get('LADA_DIST_DIR', 'dist')).resolve()
    exe = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else folder / 'Lada.app/Contents/MacOS/edo'
    check(exe, folder)
