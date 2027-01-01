"""Write editable FL and MIDI starters from the two outgoing VST3 states.

Run after LADA_INSTRUMENT_FIXTURES=1 scripts/test-instruments.sh headless.
The music, synth programs and FL project are all original to Lada. The
pattern record layout follows https://pyflp.readthedocs.io/en/latest/_modules/pyflp/pattern.html
"""
import argparse
import json
from pathlib import Path
import struct

from fl_project import generator, project

BPM = 112
PPQ = 96
END = PPQ * 16
FOLDER = Path('/Library/Audio/Plug-Ins/VST3')
FIXTURES = Path('target/synth-test')

# In 24 EDO with a -24 step keyboard shift, key 69 is 220 Hz.
# Each part works alone. On the first and fourth bars a third halfway
# between minor and major slips down a quarter tone in the other voice.
# Columns are position and gate in sixteenths, scale steps and velocity.
RIFT = (
    (0, 9, 0, 104), (10, 1, 24, 58), (11, 1, 14, 74), (13, 2, 7, 86), (15, 1, 6, 65),
    (16, 5, -10, 103), (22, 1, 4, 63), (25, 2, 9, 76), (28, 4, 14, 92),
    (32, 3, -6, 99), (36, 1, 8, 61), (38, 6, 18, 83), (45, 1, 13, 62),
    (48, 7, 0, 109), (56, 1, 7, 76), (58, 1, 6, 61), (60, 4, 0, 87),
)
WAVE = (
    (1, 5, 14, 93), (1, 3, 7, 84), (4, 2, 6, 85), (6, 2, 0, 74),
    (9, 2, 7, 104), (11, 4, 14, 85), (14, 2, 19, 62),
    (16, 6, 14, 96), (16, 7, 4, 75), (22, 1, 9, 80), (23, 2, 14, 91),
    (26, 2, 21, 92), (28, 2, 23, 75), (30, 2, 24, 64),
    (32, 6, 32, 89), (32, 4, 8, 73), (36, 2, 31, 82), (38, 5, 24, 84),
    (38, 6, 8, 75), (44, 2, 15, 68), (46, 2, 14, 96),
    (49, 3, 7, 96), (49, 6, 19, 73), (52, 4, 6, 93),
    (55, 2, 14, 100), (57, 2, 19, 76), (59, 5, 24, 97), (60, 4, 0, 79),
)


def phrase(kind):
    origin, notes = (39, RIFT) if kind == 'Rift' else (63, WAVE)
    def delay(at):
        return 2 if at % 2 and kind == 'Wave' else 0
    return [(at * 24 + delay(at), gate * 24 - 3, origin + steps, velocity)
            for at, gate, steps, velocity in notes]


def state(kind):
    data = (FIXTURES / f'Lada {kind}.state').read_bytes()
    signature, length = struct.unpack_from('<II', data)
    if signature != 0x3153444c or length != len(data) - 8:
        raise ValueError(f'Invalid Lada {kind} state')
    patch = json.loads(data[8:])
    if (patch['format'] != 1 or patch['edo'] != 24 or patch['transpose'] != -24 or
            patch['reference_hz'] != 440 or not patch[kind.lower()] or patch['bypass']):
        raise ValueError(f'Unexpected Lada {kind} tuning or sound')
    return data


def fl_starter(kinds, names=None):
    """Use optional, isolated test names when exercising a host without installing."""
    channels, notes = [], []
    for channel, kind in enumerate(kinds):
        name = (names or {}).get(kind, 'Lada ' + kind)
        channels.append(generator(state(kind), name=name, module=FOLDER / (name + '.vst3')))
        for start, duration, key, velocity in phrase(kind):
            notes.append((start, struct.pack('<IHHIHH8B', start, 0, channel, duration, key, 0,
                                             120, 0, 64, 0, 64, velocity, 128, 128)))
    data = b''.join(note for _, note in sorted(notes, key=lambda n: n[0]))
    return project(channels, data, bpm=BPM, bars=4)


def delta(v):
    if not 0 <= v < 16384:
        raise ValueError('This four-bar example needs at most two MIDI delta bytes')
    return bytes([128 | (v >> 7), v & 127]) if v > 127 else bytes([v])


def midi(kind):
    """Single channel, no bend stream. The receiving instrument owns the tuning."""
    name = f'Lada {kind} / 24 EDO / -24 steps'.encode('ascii')
    track = bytearray(b'\x00\xff\x03' + delta(len(name)) + name)
    track += b'\x00\xff\x51\x03' + round(60_000_000 / BPM).to_bytes(3, 'big')
    events = []
    for at, duration, key, velocity in phrase(kind):
        events.extend([(at, 0x90, key, velocity), (at + duration, 0x80, key, 0)])
    previous = 0
    for tick, op, key, velocity in sorted(events):
        track += delta(tick - previous) + bytes([op, key, velocity])
        previous = tick
    track += delta(END - previous) + b'\xff\x2f\x00'
    return struct.pack('>4sIHHH4sI', b'MThd', 6, 0, 1, PPQ, b'MTrk', len(track)) + track


def write(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for kind in ['Rift', 'Wave']:
        prefix = folder / f'Lada {kind} - 24 EDO'
        prefix.with_suffix('.flp').write_bytes(fl_starter([kind]))
        prefix.with_suffix('.mid').write_bytes(midi(kind))
    (folder / 'Rift and Wave - 24 EDO.flp').write_bytes(fl_starter(['Rift', 'Wave']))
    (folder / 'Read me.txt').write_text("""Lada by Mar Zinger   /   24 EDO   /   112 BPM

Play the WAV for a preview rendered with these two VST3 instruments.
Install the plug-ins, then open an FL project. Each uses one
pattern on the Playlist. Open the piano roll on either channel. Two
adjacent notes are a quarter tone apart. The duo needs both instruments.

For other DAWs, add a fresh Lada Rift or Wave to a MIDI track. Click
12 EDO, choose 24 EDO and click −oct once. MIDI 69 should read 220 Hz.
Drop the matching MIDI file at bar 1. Start the second file on a second
instrument at the same bar to play them together.

В WAV можно услышать дуэт обоих синтезаторов до установки.
Установите инструменты VST3 и откройте проект FL Studio. В плейлисте
один паттерн. Откройте пианоролл нужного канала. Между соседними
клавишами четверть тона. Для дуэта установите оба инструмента.

В другой DAW добавьте новый экземпляр Lada Rift или Wave. Нажмите
12 EDO, выберите 24 EDO и один раз нажмите «−окт». У MIDI 69 должно
быть 220 Гц. Перетащите одноимённый MIDI на первый такт. Для дуэта
расположите вторую партию с другим инструментом на том же такте.
""", encoding='utf-8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    write(parser.parse_args().folder)
