import os, subprocess, sys
from pathlib import Path
from harness.elf import sizes
root = Path(__file__).resolve().parent
for crate, bins in [(root/'gen'/c, None) for c in sys.argv[1:] if c != 'direct'] + ([(root/'direct', ('array','keys','array_dec','array_enc'))] if 'direct' in sys.argv[1:] else []):
    for profile in ('release', 'release-s'):
        td = root.parent / 'target' / 'spike' / crate.name
        subprocess.run(['cargo','build','--quiet','--target','thumbv7m-none-eabi','--profile',profile], cwd=crate, check=True,
            env={**os.environ, 'CARGO_TARGET_DIR': str(td), 'CARGO_ENCODED_RUSTFLAGS': '-Csymbol-mangling-version=v0'})
        for name in bins or (next(l.split('"')[1] for l in (crate/'Cargo.toml').read_text().splitlines() if l.startswith('name')),):
            elf = td/'thumbv7m-none-eabi'/profile/name
            print(f"{crate.name}:{name} {profile} flash={sizes(elf).flash}")
