"""Back up or recover a UTF-8 key=value file. Close the application first."""
import argparse
import hashlib
import os
from pathlib import Path
import tempfile


def plausible(data, *, allow_partial=False):
    if not data or b'\0' in data:
        return False
    try:
        text = data.decode('utf-8-sig')
    except UnicodeDecodeError:
        return False
    found = False
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith(('#', ';')):
            continue
        key, sep, value = line.partition('=')
        if key.strip() and sep and value.strip():
            found = True
        elif not allow_partial:
            return False
    return found


def write(path, data, *, preserve=False):
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix=path.name + '.', delete=False) as out:
        tmp = Path(out.name)
        try:
            out.write(data)
            out.flush()
            os.fsync(out.fileno())
        except OSError:
            out.close()
            tmp.unlink(missing_ok=True)
            raise
    if preserve:
        return tmp
    try:
        os.replace(tmp, path)
    finally:
        tmp.unlink(missing_ok=True)
    return path


def run(action, path):
    backup = path.with_name(path.name + '.bak')
    for item in (path, backup):
        if item.is_symlink() or (item.exists() and not item.is_file()):
            raise ValueError(f'Not a regular file: {item}')
    try:
        current = path.read_bytes()
    except FileNotFoundError:
        current = None
    if action == 'backup':
        if current is None or not plausible(current):
            raise ValueError('Missing or malformed settings; backup not changed')
        blob = hashlib.sha256(current).hexdigest().encode() + b'\n' + current
        if backup.exists():
            previous = backup.read_bytes()
            if previous == blob:
                return backup
            verify(previous)
        return write(backup, blob)
    data = verify(backup.read_bytes())
    # Even one readable assignment warrants an explicit rollback.
    if action == 'recover' and plausible(current, allow_partial=True):
        raise ValueError('Settings look readable. Use restore only for an intentional rollback.')
    preserved = None
    if current is not None:
        preserved = write(path.with_name(path.name + '.before-restore'), current, preserve=True)
    write(path, data)
    return preserved or path


def verify(blob):
    checksum, _, data = blob.partition(b'\n')
    if checksum != hashlib.sha256(data).hexdigest().encode() or not plausible(data):
        raise ValueError('Invalid backup; no files changed')
    return data


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['backup', 'recover', 'restore'])
    parser.add_argument('file', type=Path, help='original settings path, not the .bak file')
    args = parser.parse_args()
    try:
        print(run(args.action, args.file))
    except (OSError, ValueError) as error:
        parser.exit(1, f'{error}\n')
