"""Spike for #99: the engine through its slice API (from_slice/to_slice), the same calls the direct
path replaces, over harness.generate's flat messages; fits beside the direct path's.

Usage: PYTHONPATH=. uv run python spike/direct/engine_slice.py
"""

from pathlib import Path

from harness.backends import BACKENDS
from harness.backends.backend import ROOT
from harness.elf import sizes
from harness.fit import fits
from harness.generate import render_crate
from harness.measure import GATE_TARGET, PROFILES, Measurement, build, elf_path

OUT = Path(__file__).parent / "out"
SLICE = """fn roundtrip<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    cbor_static::from_slice::<T>(input).ok().and_then(|value| cbor_static::to_slice(&value, out).ok()).unwrap_or(0)
}
"""
rows = []
for backend in ("cbor-static-array", "cbor-static-intkeys"):
	for count in (1, 2, 4, 8, 16, 32):
		files = render_crate(BACKENDS[backend], count, "flat")
		main = files["src/main.rs"]
		start = main.index("fn roundtrip<'a")
		end = main.index("fn roundtrip_strict")
		files["src/main.rs"] = main[:start] + SLICE + "\n" + main[end:]
		name = f"slice-{backend}-n{count}"
		files["Cargo.toml"] = files["Cargo.toml"].replace(f'name = "cs-flat-{backend}-n{count}"', f'name = "{name}"')
		crate = OUT / name
		for relative, content in files.items():
			(crate / relative).parent.mkdir(parents=True, exist_ok=True)
			(crate / relative).write_text(content)
		for profile in PROFILES:
			target = ROOT / "target" / "spike" / f"slice-{backend}"
			build(crate, GATE_TARGET, profile, (), target)
			flash = sizes(elf_path(target, GATE_TARGET, profile, name)).flash
			rows.append(Measurement(f"slice-{backend}", "flat", GATE_TARGET, profile, count, flash, 0, ""))
			print(f"{name} {profile} flash={flash}")
for f in fits(rows, lambda m: m.flash):
	print(f"fit {f.backend} {f.profile}: fixed {f.intercept:,.0f} + {f.per_type:,.0f}/type, n32 {f.flash_n32:,}")
