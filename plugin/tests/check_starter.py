"""Verify the encoded FL and MIDI starters and render their actual VST3 states.

This is a release test for the fixed, original four-bar examples. Only the
records used by our writer are accepted. It isn't a general FL file reader.
"""
import argparse
from array import array
import base64
import json
import math
from pathlib import Path
import struct
import subprocess
import sys
import wave

from instrument_projects import BPM, END, FIXTURES, FOLDER, PPQ, phrase, state

KINDS = ('Rift', 'Wave')
DUET = 'Rift and Wave - 24 EDO'
RATE = 48000


def check(ok, what):
    if not ok:
        raise ValueError(f'Start / {what}')


def fl_events(data):
    marker, n, fmt, channels, division, body, size = struct.unpack_from('<4sIHHH4sI', data)
    check((marker, n, fmt, division, body, size) ==
          (b'FLhd', 6, 0, PPQ, b'FLdt', len(data) - 22), 'FL header')
    events = {}
    i = 22
    while i < len(data):
        tag = data[i]
        i += 1
        length = 1 << (tag // 64)
        if tag >= 192:
            length = shift = 0
            while True:
                byte = data[i]
                length |= (byte & 127) << shift
                i += 1
                if byte < 128:
                    break
                shift += 7
        check(i + length <= len(data), 'FL event length')
        events.setdefault(tag, []).append(data[i:i + length])
        i += length
    check(events[156] == [struct.pack('<I', BPM * 1000)], 'FL tempo')
    check(struct.unpack_from('<IHHI', events[233][0]) == (0, 20480, 20481, END), 'Playlist')
    check(len(events[213]) == channels, 'channel count')
    return events


def chunks(data, version):
    check(int.from_bytes(data[:4], 'little') == version, 'wrapper version')
    i = 4
    result = {}
    while i < len(data):
        tag, size = struct.unpack_from('<IQ', data, i)
        i += 12
        check(i + size <= len(data), 'wrapper chunk')
        result[tag] = data[i:i + size]
        i += size
    return result


def read_flp(path, kinds):
    events = fl_events(path.read_bytes())
    check(len(events[213]) == len(kinds), path.name)
    parts = {}
    for ch, kind in enumerate(kinds):
        wrapper = chunks(events[213][ch], 8)
        name = f'Lada {kind}'
        check(wrapper[54].decode() == name and
              Path(wrapper[55].decode()) == FOLDER / (name + '.vst3'), f'{name} instrument')
        program = chunks(wrapper[53], 1)[3]
        check(program == state(kind), f'{name} program')
        parts[kind] = (program, [])
    for at, flags, ch, gate, key, group, fine, _, _, _, pan, vel, _, _ in struct.iter_unpack(
            '<IHHIHH8B', events[224][0]):
        check((flags, group, fine, pan) == (0, 0, 120, 64), 'note controls')
        check(at + gate <= END and 0 < vel < 128 and key < 128, 'note range')
        parts[kinds[ch]][1].append((at, gate, key, vel))
    return parts


def read_midi(data):
    header = struct.unpack_from('>4sIHHH4sI', data)
    check(header == (b'MThd', 6, 0, 1, PPQ, b'MTrk', len(data) - 22), 'MIDI header')
    events = []
    i, tick, tempo = 22, 0, None
    while i < len(data):
        delta = 0
        while True:
            byte = data[i]
            i += 1
            delta = delta * 128 + (byte & 127)
            if byte < 128:
                break
        tick += delta
        op, key, value = data[i:i + 3]
        i += 3
        if op == 255:
            if key == 81:
                tempo = int.from_bytes(data[i:i + value], 'big')
            elif key == 47:
                check(i == len(data) and tick == END, 'MIDI end')
            i += value
        else:
            check(op in (128, 144) and (op == 144) == (value > 0), 'MIDI channel and velocity')
            events.append((tick, key, value))
    check(tempo == round(60_000_000 / BPM) and data[-3:] == b'\xff\x2f\x00', 'MIDI tempo or ending')
    return events


def render(folder):
    parts = read_flp(folder / (DUET + '.flp'), KINDS)

    def frame(tick):
        return round(tick * RATE * 60 / (BPM * PPQ))

    frames = frame(END) + 2 * RATE
    for kind, (program, notes) in parts.items():
        name = f'Lada {kind} - 24 EDO'
        solo = read_flp(folder / (name + '.flp'), [kind])
        check(solo[kind] == (program, notes) and notes == phrase(kind), name)
        timed = []
        for i, (start, gate, key, vel) in enumerate(notes):
            timed.extend([(start, key, vel, i), (start + gate, key, 0, i)])
        timed.sort(key=lambda hit: (hit[0], hit[2] != 0, hit[1]))
        check([e[:3] for e in timed] == read_midi((folder / (name + '.mid')).read_bytes()), name + ' MIDI')
        score = dict(state=base64.b64encode(program).decode('ascii'), tempo=BPM, frames=frames,
                     events=[(frame(t), k, v, i) for t, k, v, i in timed])
        (FIXTURES / f'Lada {kind}.starter.json').write_text(json.dumps(score), encoding='utf-8')
    subprocess.run(['scripts/test-instruments.sh', 'starter'], check=True)
    stereo = []
    for kind in KINDS:
        pcm = array('f', (FIXTURES / f'Lada {kind}.starter.f32').read_bytes())
        check(len(pcm) == frames * 2 and max(map(abs, pcm)) > .01, kind + ' signal')
        stereo.append(pcm)
    mixed = array('f', (a + b for a, b in zip(*stereo)))
    peak = max(map(abs, mixed))
    check(.01 < peak < .95, 'duet headroom')
    # Preserve the plug-ins’ relative levels. Fade the last 80 ms of the
    # room in case a long resonance extends beyond the two-second tail.
    end = round(RATE * .08)
    pcm = array('h', (round(32767 * x * min(1., (frames - 1 - i // 2) / end))
                      for i, x in enumerate(mixed)))
    if sys.byteorder != 'little':
        pcm.byteswap()
    with wave.open(str(folder / (DUET + '.wav')), 'wb') as out:
        out.setparams((2, 2, RATE, 0, 'NONE', ''))
        out.writeframes(pcm.tobytes())
    print(f'FL projects and MIDI agree. Duet peak {20 * math.log10(peak):.2f} dBFS.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    render(parser.parse_args().folder)
