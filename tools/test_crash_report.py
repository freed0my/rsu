import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class CrashReport(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.manifest = self.root / 'manifest.json'
        self.manifest.write_text(json.dumps({'version': '1.2.3', 'commit': 'a'*40, 'private': 'SECRET'}))

    def launch(self, program, code):
        cmd = [sys.executable, str(Path(__file__).with_name('crash_report.py')), '--manifest', str(self.manifest),
               '--out', str(self.root / 'reports'), '--', sys.executable, '-c', program]
        result = subprocess.run(cmd, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, code, result.stderr)
        return list((self.root / 'reports').glob('*.json'))

    def test_failure_is_private(self):
        files = self.launch('import sys; print("SECRET",file=sys.stderr);sys.exit(17)', 17)
        self.assertEqual(len(files), 1)
        raw = files[0].read_text()
        self.assertNotIn('SECRET', raw)
        self.assertNotIn(str(self.root), raw)
        data = json.loads(raw)
        self.assertEqual(data['exit_code'], 17)
        self.assertEqual(data['version'], '1.2.3')
        self.assertEqual(data['commit'], 'a'*40)
        self.assertTrue(data['system'])
        self.assertEqual(data['kind'], 'nonzero_exit')
        self.assertEqual(len(self.launch('raise SystemExit(17)', 17)), 2)

    def test_clean(self):
        self.assertEqual(self.launch('pass', 0), [])

    def test_bad_manifest(self):
        self.manifest.write_text('broken')
        report, = self.launch('raise SystemExit(1)', 1)
        self.assertIsNone(json.loads(report.read_text())['version'])

    @unittest.skipIf(sys.platform == 'win32', 'POSIX signals')
    def test_signal(self):
        report, = self.launch('import os, signal; os.kill(os.getpid(), signal.SIGTERM)', 143)
        self.assertEqual(json.loads(report.read_text())['signal'], 'SIGTERM')
