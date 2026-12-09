"""Spike for #99: one direct array type beside one text-keyed type the direct path does not cover,
which goes through the engine's from_slice/to_slice; against both types on the engine.

Usage: PYTHONPATH=. uv run python spike/direct/mixed.py
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from gen import PRELUDE, direct_type  # noqa: E402

from harness.backends import BACKENDS  # noqa: E402
from harness.backends.backend import ROOT, path_dependency  # noqa: E402
from harness.elf import sizes  # noqa: E402
from harness.generate import messages, render_message  # noqa: E402
from harness.measure import GATE_TARGET, PROFILES, build, elf_path  # noqa: E402
from harness.model import KeyForm  # noqa: E402
from harness.templates import render  # noqa: E402

OUT = Path(__file__).parent / "out"
ENGINE = """fn engine<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    cbor_static::from_slice::<T>(input).ok().and_then(|value| cbor_static::to_slice(&value, out).ok()).unwrap_or(0)
}
"""
direct_msg, text_msg = messages(2, "flat")
CRATES = {
	"mixed-direct-array-engine-text": (
		PRELUDE + ENGINE,
		direct_type(direct_msg, KeyForm.ARRAY, False, False)
		+ f"fn {direct_msg.fn_name}(input: &[u8], out: &mut [u8]) -> usize {{ roundtrip::<{direct_msg.name}>(input, out) }}\n",
	),
	"engine-array-engine-text": (
		ENGINE,
		render_message(BACKENDS["cbor-static-array"], direct_msg)
		+ f"fn {direct_msg.fn_name}(input: &[u8], out: &mut [u8]) -> usize {{ engine::<{direct_msg.name}>(input, out) }}\n",
	),
}
text = render_message(BACKENDS["cbor-static"], text_msg) + (
	f"fn {text_msg.fn_name}(input: &[u8], out: &mut [u8]) -> usize {{ engine::<{text_msg.name}>(input, out) }}\n"
)
for name, (prelude, first) in CRATES.items():
	crate = OUT / name
	files = {
		"Cargo.toml": render("Cargo.toml", name=name, dependencies=path_dependency("cbor-static", ROOT / "cbor-static")),
		"src/main.rs": render(
			"main.rs",
			attributes="",
			prelude=prelude,
			items=first + "\n" + text,
			calls="\n".join(f"    black_box({m.fn_name}(input, out));" for m in (direct_msg, text_msg)),
		),
	}
	for relative, content in files.items():
		(crate / relative).parent.mkdir(parents=True, exist_ok=True)
		(crate / relative).write_text(content)
	for profile in PROFILES:
		target = ROOT / "target" / "spike" / "mixed"
		build(crate, GATE_TARGET, profile, (), target)
		print(f"{name} {profile} flash={sizes(elf_path(target, GATE_TARGET, profile, name)).flash}")
