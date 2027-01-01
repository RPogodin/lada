"""Write a minimal FL Studio 20 test project around Lada Roll's OWN component
state. Needs no existing project or VST preset. The Playlist contains a timed
empty pattern. The four test pitches live exclusively in Lada's piano roll.

Run after LADA_ROLL_FIXTURES=1 scripts/test-roll-host.sh headless.
Format notes: https://pyflp.readthedocs.io/en/stable/reference/events.html
"""
import argparse
import json
from pathlib import Path
import plistlib
import struct

MODULE = Path('/Library/Audio/Plug-Ins/VST3/Lada Roll.vst3')
NAME = 'Lada Roll'
VERSION = [(199, b'20.0.5.91\0'), (28, 3)]


def event(tag, data):
    if isinstance(data, int):
        data = data.to_bytes(1 << (tag // 64), 'little', signed=data < 0)
    prefix = bytearray([tag])
    if tag >= 192:
        n = len(data)
        while n >= 128:
            prefix.append((n & 127) | 128)
            n >>= 7
        prefix.append(n)
    return bytes(prefix) + data


def file_bytes(fmt, channels, ppq, items):
    body = b''.join(event(*pair) for pair in items)
    return struct.pack('<4sIHHH4sI', b'FLhd', 6, fmt, channels, ppq, b'FLdt', len(body)) + body


def label(name):
    return (name + '\0').encode('utf-16-le')


def chunk(tag, data):
    return struct.pack('<IQ', tag, len(data)) + data


def generator(state=None, port_in=-1, port_out=-1, *, name=None, module=None):
    name = name or NAME
    module = module or MODULE
    flags = struct.pack('<13I', 0, 0, 2, 0, 16, *([0]*8))
    data = struct.pack('<I', 8)
    if port_in >= 0 or port_out >= 0:
        data += chunk(1, struct.pack('<iiI', port_in, port_out, 2))
    data += chunk(2, struct.pack('<BiiBBHIII', 0, -1, -1, 8, 125, 80, 0, 1, 0))
    data += chunk(50, struct.pack('<4I', 7, 0, 0, 0))
    data += chunk(52, bytes(16))
    data += chunk(54, name.encode())
    data += chunk(55, str(module).encode())
    if state is not None:
        # Component state, not the full .vstpreset container.
        settings = chunk(1, struct.pack('<16I', 1, *([0] * 15)))
        param_ids = chunk(4, struct.pack('<3I', 2, 1, 2))
        data += chunk(53, struct.pack('<I', 1) + settings + chunk(3, state) + param_ids)
    return [(201, label('Fruity Wrapper')), (212, flags), (203, label(name)), (213, data)]


def project(generators, notes=b'', bpm=120, bars=1):
    data = VERSION + [(156, bpm*1000), (67, 1), (9, 0), (11, 0), (80, 0), (17, 4), (18, 4),
                      (30, 1), (231, label('Unsorted')), (146, -1), (65, 1)]
    if notes:
        data.append((224, notes))
    for channel, gen in enumerate(generators):
        data += [(64, channel), (21, 4)] + gen + [
            (0, 1), (22, 1), (219, struct.pack('<6I', 6400, 10000, 0, 256, 0, 0))]
    end = bars*384
    clip = struct.pack('<IHHIHHHHIff', 0, 20480, 20481, end, 198, 0, 0, 64, 0, 0., float(end))
    data += [(143, 3), (20, 0), (233, clip)]
    return file_bytes(0, len(generators), 96, data)


def state_and_sheet(name):
    state = Path('target/roll-test', name+'.state').read_bytes()
    signature, size = struct.unpack_from('<II', state)
    assert signature == 0x0152414c and size == len(state)-8
    root = plistlib.loads(state[8:])
    sheet = json.loads(root['sheet'])['sheet']
    return state, sheet


def write(folder, name, test):
    folder.mkdir(exist_ok=True, parents=True)
    state, sheet = state_and_sheet(name)
    (folder / (name+'.flp')).write_bytes(project([generator(state)]))
    if name != 'reference':
        return
    (folder/'Lada Roll.fst').write_bytes(file_bytes(48, 2, 48, VERSION + generator()))
    (folder/'reference.lada').write_text(json.dumps(sheet, indent=2, ensure_ascii=False)+'\n')
    if test:
        notes = b''.join(struct.pack('<IHHIHH8B', i*96, 0, 0, 72, 69+i, 0,
                                    120, 0, 64, 0, 64, 100, 128, 128) for i in range(4))
        (folder/'live.flp').write_bytes(project([generator()], notes))
        midi, _ = state_and_sheet('midi')
        (folder/'ports.flp').write_bytes(project([generator(midi, port_out=37),
                                                  generator(port_in=37)]))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('folder', type=Path)
    parser.add_argument('name', nargs='?', default='reference', choices=['reference', 'omni', 'omni-vst', 'dls'])
    parser.add_argument('--test', action='store_true')
    args = parser.parse_args()
    write(args.folder, args.name, args.test)
