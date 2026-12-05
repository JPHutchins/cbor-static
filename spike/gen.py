import sys
from pathlib import Path
from harness.backends import BACKENDS
from harness.generate import render_crate
out = Path(sys.argv[1])
for shape in ("flat",):
    for name in ("cbor-static", "postcard"):
        for n in (1, 2, 4):
            files = render_crate(BACKENDS[name], n, shape)
            for rel, c in files.items():
                p = out / f"{shape}-{name}-n{n}" / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text(c)
