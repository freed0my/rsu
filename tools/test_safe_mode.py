import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


@unittest.skipUnless(os.getenv('RSU_TEST_WINEPREFIX'), 'needs isolated RSU_TEST_WINEPREFIX and MinGW')
class SafeMode(unittest.TestCase):
    def test_exit_report(self):
        with tempfile.TemporaryDirectory(prefix='safe mode ') as tmp:
            root = Path(tmp)
            shutil.copy(Path(__file__).with_name('safe-mode.cmd'), root)
            subprocess.run(['x86_64-w64-mingw32-gcc', '-x', 'c', '-', '-o', 'rsu.exe'], cwd=root,
                           input='#include <stdio.h>\n#include <stdlib.h>\nint main(void){puts("SECRET");return atoi(getenv("TEST_RC"));}', text=True, check=True)
            env = dict(os.environ, WINEPREFIX=os.environ['RSU_TEST_WINEPREFIX'], WINEDEBUG='-all', XDG_RUNTIME_DIR=tmp)
            for key in ('DISPLAY', 'WAYLAND_DISPLAY'):
                env.pop(key, None)
            for code in (0, 17):
                out = root / str(code)
                out.mkdir()
                (root / 'probe.cmd').write_bytes(f'@set "TEMP=%CD%\\{code}"\r\n@safe-mode.cmd\r\n'.encode())
                result = subprocess.run(['wine', 'cmd', '/d', '/c', 'probe.cmd'],
                                        cwd=root, env=dict(env, TEST_RC=str(code)), timeout=30)
                self.assertEqual(result.returncode, code)
                log, = out.glob('rsu-safe-*/startup.log')
                self.assertIn(f'Exit code: {code}', log.read_text())
                report = log.with_name('failure.json')
                self.assertEqual(report.exists(), bool(code))
                if code:
                    self.assertEqual(json.loads(report.read_text()), {'kind': 'nonzero_exit', 'exit_code': code, 'safe_mode': True})
