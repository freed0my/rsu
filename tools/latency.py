"""Run after cargo build --offline --release -p rsu. Use --evdev only in a dedicated input test."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / 'target/release/rsu'


def parse(text):
    metrics = {}
    for line in text.splitlines():
        if not line.startswith('latency_v1 '):
            continue
        _, name, *values = line.split()
        count, width, last, p50, p95, p99, p999, peak = map(int, values)
        if not count:
            metrics[name] = None
            continue
        row: dict[str, int | None] = dict(n=count, bucket_ns=width, last_bucket=last, max_ns=peak)
        # Last bucket includes all overflows. Do not report its edge as a measured tail.
        for q, value in [(500, p50), (950, p95), (990, p99), (999, p999)]:
            key = 'p999_ns' if q == 999 else f'p{q // 10}_ns'
            row[key] = None if q * count > 1000 * (count - last) else value
        metrics[name] = row
    if not metrics.get('frame'):
        raise ValueError('Missing frame samples. Rebuild the release client.')
    return metrics


def runtime_status(lines):
    """Last reported events from one run, not the current driver state."""
    reflex = screen = audio = 'Unknown'
    counts = None
    for raw in lines:
        line = raw.strip()
        if line.startswith('reflex=off'):
            reflex = 'Off'
        elif match := re.fullmatch(r'reflex=(on|boost) configured', line):
            reflex = match[1].title()
            counts = None
        elif match := re.fullmatch(r'reflex sleeps=(\d+) completed=(\d+)', line):
            counts = int(match[1]), int(match[2])
        elif line == 'fullscreen=exclusive acquired':
            screen = 'Exclusive acquired'
        elif line.startswith('fullscreen=borderless'):
            screen = 'Borderless'
        elif line.startswith('fullscreen release:'):
            screen = 'Unknown (release error)'
        elif line.startswith('WASAPI interrupted:'):
            audio = 'Interrupted'
        elif line.startswith(('rsu: no audio', 'WASAPI low unavailable:')):
            audio = 'Unavailable' if line.startswith('rsu:') else 'Low unavailable'
        elif match := re.fullmatch(r'WASAPI shared: (\d+) Hz, buffer \d+ frames, period (default|\d+)', line):
            rate, period = int(match[1]), match[2]
            audio = 'Shared default' if period == 'default' else 'Unknown'
            if rate and period != 'default' and int(period):
                audio = f'Low (shared), period {period} frames / {1000 * int(period) / rate:.2f} ms'
    if reflex in ('On', 'Boost') and (not counts or not counts[0] or counts[0] != counts[1]):
        reflex += ' configured, completion unconfirmed'
    if counts:
        reflex += f' ({counts[1]}/{counts[0]} sleeps completed)'
    return f'Reflex: {reflex}\nFullscreen: {screen}\nWASAPI: {audio}'


def main():
    parser = argparse.ArgumentParser(description='Windowed silent rsu! timing pattern; one warmup, then repeated runs.')
    parser.add_argument('--seconds', type=int, default=10)
    parser.add_argument('--runs', type=int, default=3)
    parser.add_argument('--fps', type=int, default=1000)
    parser.add_argument('--evdev', action='store_true', help='enable device input; verify input thread in logs')
    parser.add_argument('--status', type=argparse.FileType('r', encoding='utf-8', errors='replace'),
                        metavar='LOG', help='show last reported backend events from one run (- for stdin); no launch')
    args = parser.parse_args()
    if args.status is not None:
        print(runtime_status(args.status))
        return
    if min(args.seconds, args.runs) < 1 or args.fps < 0:
        parser.error('positive seconds and runs required; fps must be nonnegative')
    cmd = [str(BIN), '--windowed', '--pattern', '--volume', '0', '--effects', '0', '--fps-cap', str(args.fps)]
    if not args.evdev:
        cmd.append('--no-evdev')
    output = ROOT / 'target/latency' / str(time.time_ns())
    output.mkdir(parents=True)
    runs = []
    data = dict(command=cmd, seconds=args.seconds, kernel=platform.release(),
                sha256=hashlib.sha256(BIN.read_bytes()).hexdigest(), runs=runs)
    print(output, flush=True)
    with tempfile.TemporaryDirectory() as config:
        env = dict(os.environ, XDG_CONFIG_HOME=config, RSU_LATENCY_REPORT='1')
        for i in range(args.runs + 1):
            seconds = args.seconds if i else 2
            result = subprocess.run(cmd + ['--smoke', str(seconds)], env=env, cwd=ROOT,
                                    capture_output=True, text=True, timeout=seconds + 15)
            (output / f'{i}.log').write_text(result.stderr + result.stdout)
            result.check_returncode()
            row = parse(result.stdout)
            if i:
                runs.append(row)
    (output / 'report.json').write_text(json.dumps(data, indent=2) + '\n')
    for name in runs[0]:
        values = [r[name]['p99_ns'] if r[name] else None for r in runs]
        measured = [v for v in values if v is not None]
        if len(measured) == len(runs):
            print(name, 'p99 ns:', values, 'median:', statistics.median(measured))
        else:
            print(name, 'p99 unavailable or saturated:', values)


if __name__ == '__main__':
    main()
