#!/usr/bin/env python3
"""Build a local release from one Git commit, preserving other distributions."""
import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import wave
import zipfile


ROOT = Path(__file__).resolve().parents[1]
APP = 'Lada-macOS.zip'
ROLL = 'LadaRoll-macOS.zip'
INSTRUMENTS = 'Lada-Instruments-macOS.zip'


def run(*args, cwd, env=None, **options):
    return subprocess.run(args, cwd=cwd, env=env, check=True, **options)


def pack(output, files):
    with zipfile.ZipFile(output, 'x', zipfile.ZIP_DEFLATED) as archive:
        for path in files:
            archive.write(path, path.name)


def wave_edition(exe, source, output, env):
    """Export the first-launch score and render that exact saved project."""
    folder = source / 'target/wave-demo'
    folder.mkdir()
    args = [exe, '--workspace', folder / 'session']
    request = {'method': 'demo', 'args': {'revision': 1, 'wave': True}, 'id': 1}
    reply = run(*args, 'ui-stdio', cwd=source, env=env, input=json.dumps(request) + '\n',
                capture_output=True, text=True)
    if 'value' not in json.loads(reply.stdout):
        raise ValueError('Could not load the Wave demo')
    score = folder / 'Warm Current - Lada Wave.lada'
    audio = score.with_suffix('.wav')
    run(*args, 'export', score, cwd=source, env=env)
    project = json.loads(score.read_bytes())['project']
    if len(project['tracks']) != 4 or any('wave' not in t or 'external' in t for t in project['tracks']):
        raise ValueError('Wave demo must use four internal patches')
    run(*args, 'render', score, audio, '--lufs', '-14', '--peak', '-1', '--limit-db', '0',
        cwd=source, env=env)
    with wave.open(str(audio)) as stream:
        if (stream.getnchannels(), stream.getsampwidth(), stream.getframerate()) != (2, 3, 48000):
            raise ValueError('Expected stereo 48 kHz PCM24')
        if stream.getnframes() < 48000 * 10 or len(set(stream.readframes(96000))) < 128:
            raise ValueError('Empty or short Wave render')
    pack(output / 'Lada-Wave.zip', [score, audio])


def audit(folder, version, bank_hash):
    """Check the files listeners actually download, including version stamps."""
    bundles = {APP: ['Lada.app'], ROLL: ['LadaRoll/Lada Roll.vst3'],
               INSTRUMENTS: ['Lada Instruments/Lada Rift.vst3', 'Lada Instruments/Lada Wave.vst3']}
    for path in sorted(folder.glob('*.zip')):
        with zipfile.ZipFile(path) as archive:
            names = archive.namelist()
            if not names or len(set(names)) != len(names):
                raise ValueError(f'Empty archive or duplicate names in {path.name}')
            for info in archive.infolist():
                name = info.filename
                if (Path(name).is_absolute() or any(p.startswith('.') or p == '__MACOSX'
                                                    for p in Path(name).parts)
                        or stat.S_ISLNK(info.external_attr >> 16)):
                    raise ValueError(f'Unexpected path in {path.name}: {name}')
                data = archive.read(info)  # checks the CRC
                if name.endswith('/bank.pcm') and hashlib.sha256(data).hexdigest() != bank_hash:
                    raise ValueError(f'Acoustic bank mismatch in {path.name}')
                if ('/Contents/MacOS/' in name or '/Contents/Helpers/' in name) and any(marker in data for marker in
                                                      (b'/Users/', b'/private/var/folders/', b'/Volumes/')):
                    raise ValueError(f'Build-machine path in {name}')
            for bundle in bundles.get(path.name, []):
                base = bundle + '/Contents/'
                plist = plistlib.loads(archive.read(base + 'Info.plist'))
                if plist['CFBundleShortVersionString'] != version:
                    raise ValueError(f'Wrong product version in {path.name}')
                if path.name == INSTRUMENTS:
                    name = Path(bundle).stem
                    if plist['CFBundleExecutable'] != name:
                        raise ValueError(f'Wrong VST3 name in {bundle}')
                    archive.getinfo(base + 'Helpers/lada-vst-mcp')
                    archive.getinfo(base + 'Resources/instrument.html')
                    archive.getinfo(base + 'Resources/Steinberg-MIT.txt')
                else:
                    archive.getinfo(base + 'Resources/assets/acoustic/bank.pcm')
                archive.getinfo(base + 'MacOS/' + plist['CFBundleExecutable'])
                if path.name == APP:
                    archive.getinfo(base + 'Frameworks/LadaTracks.dylib')
                    archive.getinfo(base + 'Resources/Steinberg-MIT.txt')
                if path.name in (ROLL, INSTRUMENTS):
                    # Steinberg's tool emits trailing commas. Check both the module
                    # version and the class version exported by the factory.
                    text = archive.read(base + 'Resources/moduleinfo.json').decode()
                    if re.findall(r'"Version"\s*:\s*"([^"]+)"', text) != [version, version]:
                        raise ValueError('VST3 module and factory versions must match Cargo')
        print(f'{path.name} · {len(names)} entries verified', flush=True)


def build(source, output, sdk, version, commit):
    env = dict(os.environ, VST3_SDK=str(sdk), LADA_LANG='en')
    for key in ('NATIVE_ONLY', 'REUSE_ROLL', 'SKIP_RUST', 'LADA_ONLY_APP', 'ROLL_BUILD',
                'LADA_DIST_DIR', 'REUSE_INSTRUMENTS', 'INSTRUMENT_BUILD',
                'ROLL_BUNDLE', 'CARGO_TARGET_DIR', 'LADA_ACOUSTIC', 'REBUILD_ICON'):
        env.pop(key, None)
    env['PATH'] = str(ROOT / '.toolchain/vst-build/bin') + os.pathsep + env['PATH']
    bank = source / 'assets/acoustic'
    shutil.copyfile(ROOT / 'assets/acoustic/bank.pcm', bank / 'bank.pcm')
    run('shasum', '-a', '256', '-c', 'SHA256SUMS', cwd=bank)
    bank_hash = (bank / 'SHA256SUMS').read_text().split()[0]
    dist = source / 'dist'
    exe = dist / 'Lada.app/Contents/MacOS/edo'
    run('scripts/package-mac.sh', cwd=source, env=env)
    run('scripts/package-roll.sh', cwd=source, env=env)
    run('scripts/package-instruments.sh', cwd=source, env=env)
    with (dist / 'Lada-guide-ru.html').open('xb') as guide:
        run(exe, 'guide', cwd=source, env=dict(env, LADA_LANG='ru'), stdout=guide)
    run(sys.executable, '-I', 'scripts/listening/build.py', exe, 'target/listen',
        dist / 'Lada-listen.html', cwd=source, env=env)
    run(sys.executable, '-I', 'scripts/release-smoke.py', cwd=source, env=env)
    output.mkdir()
    wave_edition(exe, source, output, env)
    run(sys.executable, '-I', 'scripts/package-rift.py', exe, output / 'Lada-Rift.zip',
        cwd=source, env=env)
    for name in (APP, ROLL, INSTRUMENTS, 'Lada-examples.zip'):
        shutil.copyfile(dist / name, output / name)
    pack(output / 'Lada-guides.zip', [dist / 'Lada-guide.html', dist / 'Lada-guide-ru.html'])
    pack(output / 'Lada-listen.zip', [dist / 'Lada-listen.html'])
    shutil.copyfile(source / 'CHANGELOG.md', output / 'CHANGELOG.md')
    (output / 'BUILD.txt').write_text(
        f'Lada by Mar Zinger {version}\nGit commit {commit}\nmacOS 13+ · Intel and Apple Silicon\n'
        'Ad hoc signatures. No Apple notarization.\n', encoding='utf-8')
    audit(output, version, bank_hash)
    files = sorted(output.iterdir())
    sums = ''.join(f'{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}\n' for f in files)
    (output / 'SHA256SUMS.txt').write_text(sums, encoding='ascii')
    run('shasum', '-a', '256', '-c', 'SHA256SUMS.txt', cwd=output)


def main():
    sdk = Path(os.environ.get('VST3_SDK', ROOT / '.research/vst3sdk')).resolve()
    if not (sdk / 'public.sdk/source/main/macmain.cpp').is_file():
        raise SystemExit('Set VST3_SDK to a complete SDK. See plugin/BUILD.md.')
    commit = run('git', 'rev-parse', '--verify', 'HEAD', cwd=ROOT, capture_output=True,
                 text=True).stdout.strip()
    parent = ROOT / 'dist/releases'
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='.build-', dir=parent) as temp:
        work = Path(temp)
        source = work / 'source'
        source.mkdir()
        run('git', 'archive', '--format=tar', '--output', work / 'source.tar', commit, cwd=ROOT)
        run('tar', '-xf', work / 'source.tar', cwd=source)
        version = run('bash', '-ec', 'source scripts/env.sh; lada_version', cwd=source,
                      capture_output=True, text=True).stdout.strip()
        target = parent / ('v' + version)
        if target.exists():
            raise SystemExit(f'Already built: {target}')
        if not re.search(r'^## \[?' + re.escape(version) + r'\]? - \d{4}-\d{2}-\d{2}$',
                         (source / 'CHANGELOG.md').read_text(encoding='utf-8'), re.M):
            raise SystemExit(f'Add the dated changelog entry for {version} before packaging.')
        print(f'Building Lada {version} from {commit}', flush=True)
        output = work / 'artifacts'
        build(source, output, sdk, version, commit)
        output.rename(target)
    print(f'Ready: {target}')


if __name__ == '__main__':
    main()
