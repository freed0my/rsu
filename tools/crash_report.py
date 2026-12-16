"""Run a command and write a private local JSON report only on failure."""
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import platform
import re
import signal
import subprocess
import sys
import tempfile
import time


def build_info(path):
    if path is None:
        return None, None
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
    except (OSError, ValueError, RecursionError):
        return None, None
    if not isinstance(data, dict):
        return None, None
    version, commit = data.get('version'), data.get('commit')
    if not isinstance(version, str) or not re.fullmatch(r'[0-9][A-Za-z0-9.+-]{0,79}', version):
        version = None
    if not isinstance(commit, str) or not re.fullmatch(r'[0-9a-f]{40}(?:[0-9a-f]{24})?', commit):
        commit = None
    return version, commit


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--manifest', type=Path, help='manifest.json from the same release')
    parser.add_argument('--out', type=Path, default=Path('crash-reports'))
    parser.add_argument('command', nargs=argparse.REMAINDER, help='-- executable [arguments]')
    args = parser.parse_args()
    cmd = args.command[1:] if args.command[:1] == ['--'] else args.command
    if not cmd:
        parser.error('expected -- executable [arguments]')
    version, commit = build_info(args.manifest)
    started = time.monotonic()
    details = {}
    try:
        code = subprocess.run(cmd).returncode
    except OSError as exc:
        code = 127
        details.update(kind='launch_error', errno=exc.errno)
    else:
        if code == 0:
            return 0
        details['kind'] = 'nonzero_exit'
        if os.name == 'posix' and code < 0:
            try:
                name = signal.Signals(-code).name
            except ValueError:
                name = str(-code)
            details.update(kind='signal', signal=name)
        elif os.name == 'nt':
            details['windows_status'] = f'0x{code & 0xffffffff:08X}'
    # Never include arguments, raw logs, environment variables or host names.
    details.update(exit_code=code, version=version, commit=commit,
                   system=platform.system(), release=platform.release(), machine=platform.machine(),
                   ended_utc=datetime.now(timezone.utc).isoformat(), elapsed_ms=round((time.monotonic()-started)*1000))
    try:
        args.out.mkdir(mode=0o700, parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile('w', dir=args.out, prefix='failure-', suffix='.json',
                                         encoding='utf-8', delete=False) as report:
            json.dump(details, report, indent=2)
            report.write('\n')
        print(f'Report: {report.name}', file=sys.stderr)
    except OSError as exc:
        print(f'Could not write report: {exc}', file=sys.stderr)
    if os.name == 'nt' and code > 0x7fffffff:
        return code - 0x100000000
    return 128 - code if os.name == 'posix' and code < 0 else code


if __name__ == '__main__':
    sys.exit(main())
