import subprocess, sys
from pathlib import Path
from harness.elf import sizes
NM = sys.argv[1]
PAT = ("engine::text::KeyMatch", "engine::text::Utf8", "engine::skip::Skip", "decode::steps::skip")
root = Path(__file__).resolve().parent
for c in sys.argv[2:]:
    for profile in ('release', 'release-s'):
        elf = root.parent/'target'/'spike'/c/'thumbv7m-none-eabi'/profile/f'cs-{c}'
        rows = [l.split(maxsplit=3) for l in subprocess.run([NM, '-S', '-C', str(elf)], capture_output=True, text=True, check=True).stdout.splitlines()]
        hits = [(int(r[1], 16), r[3]) for r in rows if len(r) == 4 and any(p in r[3] for p in PAT)]
        print(f"{c} {profile} flash={sizes(elf).flash} machinery={sum(h[0] for h in hits)} " + "; ".join(f"{n.split('engine::')[-1]} {s}" for s, n in hits))
