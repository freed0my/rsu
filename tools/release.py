"""Local Linux x64 and Windows GNU x64 staging. Run from the workspace root."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
from zipfile import ZipFile, ZIP_DEFLATED


LINUX = 'x86_64-unknown-linux-gnu'
WINDOWS = 'x86_64-pc-windows-gnu'


def revision():
    if subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=all']):
        raise SystemExit('dirty working tree: commit or use a clean checkout before staging')
    return subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()


def validate(path, windows):
    with path.open('rb') as f:
        header = f.read(64)
        if windows and header.startswith(b'MZ'):
            f.seek(int.from_bytes(header[60:64], 'little'))
            if f.read(6) == b'PE\0\0\x64\x86':
                return
        if not windows and header.startswith(b'\x7fELF\x02\x01') and header[18:20] == b'\x3e\0':
            return
    raise SystemExit(f'Unexpected executable platform: {path}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--build-std', action='store_true', help='use local Rust sources for Windows')
    parser.add_argument('--plan', action='store_true', help='print commands only; no tests, builds or writes')
    args = parser.parse_args()
    version = tomllib.loads(Path('Cargo.toml').read_text())['workspace']['package']['version']
    if not re.fullmatch(r'[0-9][A-Za-z0-9.+-]*', version):
        parser.error('invalid workspace version')
    common = ['--offline', '--locked', '-j1', '--target-dir', 'target']
    build = ['cargo', 'build', *common, '--release', '-p', 'rsu', '--bin', 'rsu']
    commands = [['cargo', 'test', *common, '--target', LINUX, '--workspace', '--', '--test-threads=1'],
                build + ['--target', LINUX],
                build + ['--target', WINDOWS] + (['-Zbuild-std'] if args.build_std else [])]
    if args.plan:
        for command in commands:
            print(' '.join(command))
        return
    commit = revision()
    dist = Path('target/dist')
    name = f'rsu-{version}-{commit[:12]}'
    dest = dist / name
    if dest.exists():
        raise SystemExit(f'already staged: {dest}')
    for cmd in commands:
        env = os.environ.copy()
        env.pop('CARGO_BUILD_TARGET', None)
        if '-Zbuild-std' in cmd:
            env['RUSTC_BOOTSTRAP'] = '1'
        print(' '.join(cmd), flush=True)
        subprocess.run(cmd, check=True, env=env)
    dist.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=dist) as temp:
        stage = Path(temp)
        checksums = []
        for platform, binary in [('linux-x64', Path('target') / LINUX / 'release/rsu'),
                                 ('windows-x64', Path('target') / WINDOWS / 'release/rsu.exe')]:
            validate(binary, platform == 'windows-x64')
            archive = stage / f'{name}-{platform}.zip'
            with ZipFile(archive, 'x', ZIP_DEFLATED, compresslevel=3) as z:
                z.write(binary, binary.name)
                z.write('LICENSE')
            with ZipFile(archive) as z:
                if z.testzip() is not None:
                    raise SystemExit(f'corrupt archive: {archive}')
            with archive.open('rb') as f:
                checksums.append(hashlib.file_digest(f, 'sha256').hexdigest() + '  ' + archive.name)
        manifest = dict(version=version, commit=commit, commands=commands, tests='native workspace only')
        (stage / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
        (stage / 'SHA256SUMS').write_text('\n'.join(checksums) + '\n')
        if revision() != commit:
            raise SystemExit('revision changed during build')
        stage.rename(dest)
    print(dest.resolve())


if __name__ == '__main__':
    main()
