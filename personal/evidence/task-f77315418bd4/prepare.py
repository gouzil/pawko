#!/usr/bin/env python3
"""Prepare only public Cargo lock entries; this does not build or run them."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tomllib
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[3]
LOCK = Path(__file__).parent / 'native' / 'Cargo.lock'
DEST = ROOT / 'build/task-f77315418bd4-cargo/registry'
REG = 'index.crates.io-1949cf8c6b5b557f'
SOURCES = [Path('/tmp/pawko-nsh-v0111.zxAK8q/cargo/registry'), Path('/Users/gouzi/.cargo/registry')]

def index_name(name):
    if len(name) == 1: return '1/' + name
    if len(name) == 2: return '2/' + name
    if len(name) == 3: return '3/' + name[0] + '/' + name
    return name[:2] + '/' + name[2:4] + '/' + name

def checksum(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def main():
    if sys.argv[1:] not in ([], ['--fetch']): raise SystemExit('usage: prepare.py [--fetch]')
    allow_fetch = sys.argv[1:] == ['--fetch']
    pkgs = [x for x in tomllib.loads(LOCK.read_text())['package'] if x.get('source', '').startswith('registry+')]
    by_name = {}
    for item in pkgs:
        if item['source'] != 'registry+https://github.com/rust-lang/crates.io-index': raise SystemExit('unexpected registry')
        by_name.setdefault(item['name'], []).append(item)
    cache = DEST / 'cache' / REG
    index = DEST / 'index' / REG
    cache.mkdir(parents=True, exist_ok=True)
    (index / '.cache').mkdir(parents=True, exist_ok=True)
    (index / 'config.json').write_text(json.dumps({'dl': 'https://static.crates.io/crates', 'api': 'https://crates.io'}))
    for name, entries in by_name.items():
        rel = Path(index_name(name.lower()))
        target = index / '.cache' / rel
        found = None
        for source in SOURCES:
            candidate = source / 'index' / REG / '.cache' / rel
            if candidate.is_file():
                contents = candidate.read_bytes()
                if all(('"vers":"' + x['version'] + '"').encode() in contents for x in entries):
                    found = candidate; break
        if found is None: raise SystemExit('public index missing locked version: ' + name)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(found, target)
    fetched = copied = existing = 0
    for item in pkgs:
        name, version, expected = item['name'], item['version'], item['checksum']
        filename = f'{name}-{version}.crate'
        target = cache / filename
        if target.exists():
            if checksum(target) != expected: raise SystemExit('isolated archive checksum mismatch: ' + filename)
            existing += 1; continue
        for source in SOURCES:
            candidate = source / 'cache' / REG / filename
            if candidate.is_file() and checksum(candidate) == expected:
                shutil.copyfile(candidate, target); copied += 1; break
        else:
            if not allow_fetch: raise SystemExit('missing public archive: ' + filename + '; rerun with --fetch if authorized')
            with urlopen(f'https://static.crates.io/crates/{name}/{filename}', timeout=30) as response:
                data = response.read()
            if hashlib.sha256(data).hexdigest() != expected: raise SystemExit('download checksum mismatch: ' + filename)
            temporary = target.with_suffix('.part')
            temporary.write_bytes(data)
            os.replace(temporary, target)
            fetched += 1
    print(f'locked crates: {len(pkgs)}, reused: {existing}, copied: {copied}, fetched: {fetched}; checksums verified')

if __name__ == '__main__': main()
