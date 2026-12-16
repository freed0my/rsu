import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class Backup(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.file = Path(tmp.name) / 'settings with spaces'
        self.original = b'\xef\xbb\xbf# settings\r\n ; note\r\n\r\nformat = 2\r\nname = Alice=B\r\n'
        self.file.write_bytes(self.original)

    def cli(self, action, success=True):
        result = subprocess.run([sys.executable, str(Path(__file__).with_name('config_backup.py')), action, str(self.file)],
                                capture_output=True, text=True, timeout=5)
        self.assertEqual(result.returncode, 0 if success else 1, result.stderr)
        return Path(result.stdout.strip())

    def test_partial_settings_protect_snapshot_and_require_explicit_restore(self):
        saved = self.cli('backup')
        snapshot = saved.read_bytes()
        for line in (b'truncated garbage', b' = value', b'volume =  '):
            with self.subTest(line=line):
                damaged = b'format = 2\n' + line
                self.file.write_bytes(damaged)
                self.cli('recover', False)
                self.cli('backup', False)
                self.assertEqual(saved.read_bytes(), snapshot)
                self.assertEqual(self.file.read_bytes(), damaged)

    def test_recover_preserves_damage(self):
        self.cli('backup')
        self.file.write_bytes(b'\xff\x00')
        self.cli('backup', False)
        preserved = self.cli('recover')
        self.assertEqual(preserved.read_bytes(), b'\xff\x00')
        self.assertEqual(self.file.read_bytes(), self.original)

    def test_valid_edit_requires_explicit_restore(self):
        self.cli('backup')
        self.file.write_bytes(b'name = Bob')
        self.cli('recover', False)
        self.assertEqual(self.cli('restore').read_bytes(), b'name = Bob')
        self.assertEqual(self.file.read_bytes(), self.original)

    def test_missing_and_corrupt_backup(self):
        saved = self.cli('backup')
        self.file.unlink()
        self.cli('recover')
        self.assertEqual(self.file.read_bytes(), self.original)
        saved.write_bytes(saved.read_bytes()[:-1])
        self.cli('restore', False)
        self.assertEqual(self.file.read_bytes(), self.original)
