#!/usr/bin/env python3
"""macOS release check. Send the full piece through the real muted queue and MCP.
Compare both channels with the independent PCM24 export after the startup ramp.
"""
from array import array
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import wave


def rpc(process, method, path=None, **args):
    message = dict(id=1, method=method, path=path, args=args)
    process.stdin.write(json.dumps(message).encode() + b'\n')
    process.stdin.flush()
    reply = json.loads(process.stdout.readline())
    assert 'error' not in reply, reply.get('error')
    return reply['value']


def check(work, executable):
    root = Path('dist').resolve()
    song = root / 'Lada-31EDO.lada'
    reference = root / 'Lada-31EDO.wav'
    script = executable.parents[1] / 'Resources' / 'scripts' / 'sound-duplex.py'
    folder = work / 'Сессия автора'
    editor = [executable, '--workspace', folder, 'ui-stdio']
    target = work / 'Запись.wav'
    if len(sys.argv) > 2:
        script = Path(sys.argv[2]).resolve()
    client = [sys.executable, '-I', script, '--binary', executable, '--workspace', folder, '--live', '76',
              '--output', target, '--return-wav', reference]
    with subprocess.Popen(editor, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          env=dict(os.environ, LADA_TEST_QUEUE='1')) as host:
        try:
            assert rpc(host, 'ready')
            data = rpc(host, 'finderOpen', str(song))
            assert data['p']['edo'] == 31 and len(data['p']['tracks']) == 7
            with subprocess.Popen(client, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as pump:
                try:
                    code = pump.stderr.readline().decode()
                    offers = rpc(host, 'duplexInfo')['pending']
                    assert len(offers) == 1
                    key = offers[0]['id']
                    assert key[:6].upper() in code
                    rpc(host, 'duplexStart', id=key)
                    assert 'установлено' in pump.stderr.readline().decode()
                    started = time.monotonic()
                    played = False
                    printed = 0
                    resumes = 0
                    while pump.poll() is None and time.monotonic() - started < 112:
                        status = rpc(host, 'duplexInfo')['active']
                        if status and status.get('ready'):
                            resumes = max(resumes, status['resumes'])
                            if not played and status['returns'] > 70:
                                rpc(host, 'transport', revision=data['revision'], action='play', at=0)
                                played = True
                            if time.monotonic()-started >= printed:
                                print('Time', printed, 'return blocks', status['returns'], 'restarts', resumes, flush=True)
                                printed += 15
                        time.sleep(.025)
                    assert pump.poll() is not None, 'timeout'
                    report, errors = pump.communicate(timeout=10)
                    assert played and pump.returncode == 0, errors.decode()
                    stats = json.loads(report)
                    stats.pop('capture',None)
                    print(stats, flush=True)
                    assert stats['frames'] == 76 * 48000 and stats['missing_blocks'] == 0
                    assert stats['sent_blocks'] == stats['played_return']
                    # The 73 s return WAV ends once, 3 s before capture stops.
                    assert stats['return_stops'] == 1 and resumes == 0
                finally:
                    if pump.poll() is None:
                        pump.terminate()
                        pump.wait(timeout=10)
            rpc(host, 'transport', revision=data['revision'], action='stop')
            rpc(host, 'shutdown')
        finally:
            host.stdin.close()
            host.wait(timeout=15)
    with wave.open(str(target),'rb') as wav:
        take = array('h', wav.readframes(wav.getnframes()))
    with wave.open(str(reference),'rb') as wav:
        assert wav.getparams()[:3] == (2,3,48000)
        data = wav.readframes(wav.getnframes())
        expected = array('h', (round(int.from_bytes(data[i:i+3], 'little', signed=True)*32767/8388607)
                              for i in range(0,len(data),3)))
    def error(offset):
        return sum(abs(take[offset+i] - expected[i]) for i in range(4400, 15200, 223))
    shift = min(range(0, len(take)-len(expected)+1, 512), key=error)
    assert not any(take[:shift])
    assert not any(take[shift+len(expected):])
    errors = [abs(take[i+shift] - expected[i]) for i in range(480,len(expected))]
    print('Aligned offset', shift//2, 'verified stereo frames', len(errors)//2, 'maximum PCM16 error', max(errors),
          'higher than one LSB', sum(e>1 for e in errors), flush=True)
    assert max(errors) <= 1


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lada-whole-piece-') as name:
        program = sys.argv[1] if len(sys.argv)>1 else 'dist/Lada.app/Contents/MacOS/edo'
        check(Path(name), Path(program).resolve())
