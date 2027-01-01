#!/usr/bin/env python3
"""Build Radio Shadow, ten comparisons on one riff, and a Charge listening test."""
import argparse
import copy
import json
import os
from pathlib import Path
import subprocess
import tempfile
import wave
import zipfile


NOTES = """Lada Rift by Mar Zinger
Radio Shadow   /   24 EDO   /   138 BPM

Play Radio Shadow.wav or open Radio Shadow.lada in Lada 1.17 or later.
All six tracks are Rift. Try muting Bass at bar 5 and bringing it back at bar 13.
Listen for the third bending by a quarter tone over the sustained low F sharp.
Signal begins as Whisper Field and ends as Vapor Trail. Answer starts
with Reactor and opens into Star Chart.

The Riff folder contains the same ten notes on each instrument, from F sharp 3.
They share a pitch, timing and dynamics so you can compare the actual sounds.
The studio track gains, pans and automation are removed for this test.
Objects plays the same riff through four sounds shaped by the ring of
keys, a steel cable, a crystal glass and an airlock latch. Sound generated
the four short effects. Rift plays new notes from their profiles.
In Charge, compare two takes of Event Horizon. A single key repeats at
the same velocity. Listen to the fastest group and the first note after the rest.
Drop any .ladasynth file from Sounds or Objects onto Lada Rift.
Choose 24 EDO on the plug-in for a quarter tone per key. A .ladasynth file
leaves the tuning and output level in your session as they were.

Радиотень   /   24 EDO   /   138 ударов в минуту

Послушайте Radio Shadow.wav или откройте Radio Shadow.lada в Lada 1.17
или новее. Все шесть дорожек играют на Rift. Попробуйте убрать бас
в пятом такте и вернуть его в тринадцатом. Над низким фа-диезом
терция опускается на четверть тона. «Сигнал» начинает как Whisper Field
и переходит в Vapor Trail. «Ответ» соединяет Reactor и Star Chart.

В папке Riff — одни и те же десять нот от фа-диеза малой октавы.
Высота, ритм и динамика совпадают. Для сравнения мы убрали панораму,
громкость и автоматизацию отдельных дорожек.

В Objects тот же рифф звучит в четырёх тембрах. В их основе звон связки
ключей, стального троса, бокала и засова шлюза. Эти четыре коротких
эффекта созданы в Sound. Rift извлёк из них окраску и синтезирует новые ноты.
В Charge сравните две серии на Event Horizon. Высота и сила нажатия
одинаковые. Послушайте самые частые удары и первую ноту после паузы.
Перетащите любой .ladasynth из Sounds или Objects на Rift. Для четвертитонов
выберите строй 24 EDO. При загрузке .ladasynth текущий строй
и выходная громкость сохранятся.
"""


def lines(command, requests, env):
    data = b''.join(json.dumps(obj).encode() + b'\n' for obj in requests)
    result = subprocess.run(command, env=env, input=data, stdout=subprocess.PIPE, check=True)
    records = [json.loads(row) for row in result.stdout.splitlines()]
    for row in records:
        if 'error' in row or row.get('result', {}).get('isError'):
            raise ValueError(str(row)[:400])
    return records


def phrase(args, revision, env, pattern='riff'):
    """Use the same tuned pattern the editor, MCP client and plug-in play."""
    api = '2.0'
    replies = lines([*args, 'mcp', '--rift', '--review-only'], [
        dict(jsonrpc=api, id=1, method='initialize', params={
            'protocolVersion': '2025-11-25', 'capabilities': {},
            'clientInfo': {'name': 'Lada listening examples', 'version': '1'}}),
        dict(jsonrpc=api, method='notifications/initialized'),
        dict(jsonrpc=api, id=2, method='tools/call', params={
            'name': 'rift_audition', 'arguments': {
                'revision': revision, 'track': 1, 'steps': [-30], 'pattern': pattern}}),
    ], env)
    result = replies[-1]['result']['structuredContent']
    if result['committed'] or len(result['notes']) != 10:
        raise ValueError('Expected ten uncommitted notes')
    if pattern == 'riff' and result['steps'][6] - result['steps'][7] != 1:
        raise ValueError('Expected the original quarter-tone turn')
    if pattern == 'burst' and len({(n[2], n[3]) for n in result['notes']}) != 1:
        raise ValueError('The Charge comparison needs constant pitch and velocity')
    return [dict(id=i, start=start, duration=gate, step=step, velocity=v, fine=0.0)
            for i, (start, gate, step, v) in enumerate(result['notes'], 1)]


def render(args, score, out, env, target):
    subprocess.run([*args, 'render', score, out, '--lufs', str(target), '--peak', '-1.5',
                    '--limit-db', '0'], check=True, stdout=subprocess.PIPE, env=env)
    with wave.open(str(out)) as f:
        if (f.getnchannels(), f.getframerate(), f.getsampwidth()) != (2, 48000, 3):
            raise ValueError(f'Expected stereo 48 kHz PCM24 in {out}')
        if len(set(f.readframes(96000))) < 128 or f.getnframes() < 96000:
            raise ValueError(f'Silent or truncated output in {out}')
        return f.getnframes()


def edition(exe, folder, workspace):
    env = dict(os.environ, LADA_LANG='en')
    args = [exe, '--workspace', workspace]
    lines([*args, 'ui-stdio'], [dict(id=1, method='demo', args={'revision': 1, 'rift': True})], env)
    score = folder / 'Radio Shadow.lada'
    subprocess.run([*args, 'export', score], env=env, check=True, stdout=subprocess.PIPE)
    session = json.loads((workspace / 'active.json').read_bytes())
    bundle = json.loads(score.read_bytes())
    project = bundle['project']
    if project != session['project'] or project['edo'] != 24 or len(project['tracks']) != 6:
        raise ValueError('Unexpected Rift project')
    if render(args, score, score.with_suffix('.wav'), env, -16) < 28 * 48000:
        raise ValueError('Expected a complete 16-bar song')
    (folder / 'Read me.txt').write_text(NOTES, encoding='utf-8')
    sounds, riffs, objects, charge = (folder / d for d in ('Sounds', 'Riff', 'Objects', 'Charge'))
    for directory in (sounds, riffs, objects, charge):
        directory.mkdir()
    revision = session['revision']
    notes = phrase(args, revision, env)
    commands = []
    example = copy.deepcopy(bundle)
    clip = example['project']
    clip.update(bars=2, markers=[], loop_end=7680, next_note=len(notes) + 1,
                master=0.8, space=0.0, echo=0.0)

    def audition(original, name, sequence, output, presets=None):
        if not name.replace(' ', '').isalnum():
            raise ValueError('Check the demo track name')
        if presets:
            commands.append(dict(id=len(commands) + 1, method='save',
                                 path=str(presets / (name + '.ladasynth')), args={
                                     'revision': revision, 'format': 'ladasynth',
                                     'title': original['patch_name'], 'rift': original['rift']}))
        track = copy.deepcopy(original)
        track.update(notes=sequence, gain=1.0, pan=0.0)
        track.pop('automation', None)
        clip['tracks'] = [track]
        clip['title'] = name
        input_file = workspace / (name + '.lada')
        input_file.write_text(json.dumps(example), encoding='utf-8')
        render(args, input_file, output / (name + '.wav'), env, -18)

    for i, original in enumerate(project['tracks'], 1):
        if 'rift' not in original or any(k in original for k in ('wave', 'external')):
            raise ValueError('Only built-in Rift sounds should appear in this session')
        audition(original, f"{i:02} {original['name']}", notes, riffs, sounds)

    result = lines([*args, 'ui-stdio'], [dict(id=1, method='riftList', args={})], env)
    bank = {item['id']: item for item in result[0]['value']}
    lead = project['tracks'][0]
    for i in range(97, 101):
        scene = bank[i]
        if not scene['patch'].get('imprint') or not scene['patch'].get('ringing'):
            raise ValueError('Missing object profile')
        track = dict(lead, patch_name=scene['name'], rift=scene['patch'])
        audition(track, f"{i:03} {scene['name']}", notes, objects, objects)

    burst = phrase(args, revision, env, 'burst')
    for enabled, name in [(False, '01 Steady'), (True, '02 Charge')]:
        patch = dict(bank[1]['patch'], charge=enabled)
        audition(dict(lead, patch_name=bank[1]['name'], rift=patch), name, burst, charge)
    if (charge / '01 Steady.wav').read_bytes() == (charge / '02 Charge.wav').read_bytes():
        raise ValueError('Expected the burst to change when Charge is on')
    lines([*args, 'ui-stdio'], commands, env)
    for c in commands:
        data = json.loads(Path(c['path']).read_bytes())
        if data['rift'] != c['args']['rift'] or data['name'] != c['args']['title']:
            raise ValueError('Sound differs from the original project')
    if json.loads((workspace / 'active.json').read_bytes()) != session:
        raise ValueError('Building listening examples unexpectedly changed the project')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    parser.add_argument('zip', type=Path)
    parser.add_argument('--keep', type=Path, help='Also keep an unpacked copy in a new directory')
    opts = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='lada-rift-') as name:
        tmp = Path(name)
        folder = (opts.keep or tmp / 'Radio Shadow').resolve()
        folder.mkdir(parents=True)
        edition(opts.exe.resolve(), folder, tmp / 'session')
        files = sorted(path for path in folder.rglob('*') if path.is_file())
        if len(files) != 25:
            raise ValueError('Expected the score, mix, guide, ten riffs, ten sounds and two bursts')
        with zipfile.ZipFile(opts.zip, 'x', zipfile.ZIP_DEFLATED) as out:
            for path in files:
                out.write(path, 'Radio Shadow/' + path.relative_to(folder).as_posix())
    print('Radio Shadow • 24 EDO, 10 Rift sounds, 12 comparisons and full mix')


if __name__ == '__main__':
    main()
