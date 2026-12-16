import unittest
import subprocess
import sys
from pathlib import Path


class Status(unittest.TestCase):
    def report(self, text):
        proc = subprocess.run([sys.executable, str(Path(__file__).with_name('latency.py')), '--status', '-'],
                              input=text, capture_output=True, text=True, timeout=3)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        return proc.stdout

    def test_completed(self):
        s = self.report('reflex=boost configured\nreflex sleeps=8 completed=8\nfullscreen=exclusive acquired\nWASAPI shared: 48000 Hz, buffer 480 frames, period 96\n')
        for item in ['Boost', '8/8', 'Exclusive acquired', 'Low', '2.00 ms']:
            self.assertIn(item, s)

    def test_fallback(self):
        s = self.report('reflex=on configured\nreflex=off sleep: failed\nreflex sleeps=2 completed=1\nfullscreen=exclusive acquired\nfullscreen=borderless exclusive lost\nWASAPI interrupted: retry\nWASAPI shared: 48000 Hz, buffer 1440 frames, period default\n')
        for item in ['Off', '1/2', 'Borderless', 'Shared default']:
            self.assertIn(item, s)

    def test_unknown(self):
        self.assertEqual(self.report('').count('Unknown'), 3)
        self.assertIn('unconfirmed', self.report('reflex=on configured\nreflex sleeps=0 completed=0'))
