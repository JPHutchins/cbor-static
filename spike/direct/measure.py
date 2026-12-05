"""Spike for #99: builds the direct firmware like the sweep builds its crates, and checks each ELF
for the symbols the harness bans.

Usage: PYTHONPATH=. uv run python spike/direct/measure.py
"""

from pathlib import Path

from harness.backends.backend import ROOT
from harness.banned import formatting, panicking, soft_float
from harness.elf import sizes
from harness.fit import fits
from harness.measure import GATE_TARGET, PROFILES, Measurement, build, elf_path
from harness.symbols import names

OUT = Path(__file__).parent / "out"
rows = []
for crate in sorted(OUT.glob("fw-*")):
	name = f"direct-{crate.name.removeprefix('fw-')}"
	form, count = name.removeprefix("direct-").rsplit("-n", 1)
	for profile in PROFILES:
		target = ROOT / "target" / "spike" / f"direct-{form}"
		build(crate, GATE_TARGET, profile, (), target)
		elf = elf_path(target, GATE_TARGET, profile, name)
		banned = sorted(s for s in names(elf) if panicking(s) or soft_float(s) or formatting(s))
		rows.append(Measurement(f"direct-{form}", "flat", GATE_TARGET, profile, int(count), sizes(elf).flash, 0, ""))
		print(f"{form} n={count} {profile} flash={sizes(elf).flash} banned={banned or 'none'}")
for f in fits(rows, lambda m: m.flash):
	print(f"fit {f.backend} {f.profile}: fixed {f.intercept:,.0f} + {f.per_type:,.0f}/type, n32 {f.flash_n32:,}")
