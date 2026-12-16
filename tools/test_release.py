"""Exercise the local release CLI with a tiny stand-in builder, never a game build."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile


class Release(unittest.TestCase):
    def setUp(self):
        self.make_fixture()

    def make_fixture(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.cmd = [sys.executable, str(Path(__file__).with_name('release.py'))]
        self.env = {k: v for k, v in os.environ.items() if not k.startswith('GIT_')}
        self.env['PATH'] = str(self.root) + os.pathsep + self.env['PATH']
        (self.root / 'Cargo.toml').write_text('[workspace.package]\nversion="1.2.3"\n')
        (self.root / 'LICENSE').write_text('test license')
        (self.root / '.gitignore').write_text('/target/\n')
        (self.root / 'hello.c').write_text('int main(void) { return 0; }')
        builder = self.root / 'cargo'
        builder.write_text("""#!/bin/sh
set -eu
if [ "$1" = test ]; then exit "${TEST_RESULT:-0}"; fi
case "$*" in
  *'--target x86_64-pc-windows-gnu'*) cc=x86_64-w64-mingw32-gcc; out=target/x86_64-pc-windows-gnu/release/rsu.exe ;;
  *'--target x86_64-unknown-linux-gnu'*) cc=gcc; out=target/x86_64-unknown-linux-gnu/release/rsu ;;
  *) echo 'missing explicit target' >&2; exit 1 ;;
esac
mkdir -p "$(dirname "$out")"
"$cc" hello.c -o "$out"
""")
        builder.chmod(0o755)
        for args in [['init','-q'], ['add','.'], ['-c','user.name=Fixture','-c','user.email=test@example.invalid','-c','commit.gpgsign=false','commit','-qm','fixture']]:
            subprocess.run(['git', *args], cwd=self.root, env=self.env, check=True)

    def cli(self, **env):
        return subprocess.run(self.cmd, env=dict(self.env, **env), cwd=self.root, capture_output=True, text=True)

    def test_fixture_ignores_git_environment(self):
        with tempfile.TemporaryDirectory() as tmp:
            index = Path(tmp) / 'sentinel-index'
            with patch.dict(os.environ, self.env, clear=True,
                            GIT_INDEX_FILE=str(index), GIT_DIR=str(Path(tmp) / 'other.git')):
                self.make_fixture()
                self.assertFalse(index.exists())
                self.assertTrue((self.root / '.git/index').is_file())
                self.assertFalse(any(k.startswith('GIT_') for k in self.env))
                self.assertIn('cargo test', self.cli(TEST_RESULT='1').stdout)

    def test_native_targets(self):
        self.cmd.append('--plan')
        result = self.cli()
        self.assertEqual(result.returncode, 0, result.stderr)
        test, build, _ = result.stdout.splitlines()
        for command in (test, build):
            with self.subTest(command=command):
                self.assertIn('--target x86_64-unknown-linux-gnu', command.split(' -- ')[0])

    @unittest.skipUnless(shutil.which('gcc') and shutil.which('x86_64-w64-mingw32-gcc'), 'requires gcc and MinGW')
    def test_pair(self):
        result = self.cli()
        self.assertEqual(result.returncode, 0, result.stderr)
        folder, = (self.root / 'target/dist').iterdir()
        self.assertEqual(json.loads((folder/'manifest.json').read_text())['version'], '1.2.3')
        archives = sorted(folder.glob('*.zip'))
        self.assertEqual(len(archives), 2)
        for path, name, magic in zip(archives, ['rsu','rsu.exe'], [b'\x7fELF', b'MZ']):
            with zipfile.ZipFile(path) as z:
                self.assertEqual(set(z.namelist()), {name,'LICENSE'})
                self.assertTrue(z.read(name).startswith(magic))
            self.assertIn(hashlib.sha256(path.read_bytes()).hexdigest()+'  '+path.name, (folder/'SHA256SUMS').read_text())
        self.assertNotEqual(self.cli().returncode, 0)

    def test_guardrails(self):
        self.assertIn('cargo test', self.cli(TEST_RESULT='1').stdout)
        self.assertFalse(list(self.root.glob('target/dist/*')))
        (self.root/'LICENSE').write_text('changed')
        self.assertIn('dirty', self.cli().stderr)
