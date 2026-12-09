"""Spike for #99 (probe P2): today's from_slice/to_slice reaching the direct path through the
defaulted Decode/Encode hooks, which #[cbor(direct)] makes the derive override, for one array type.

Usage: PYTHONPATH=. uv run python spike/direct/hook.py
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from gen import direct_type  # noqa: E402

from harness.backends import BACKENDS  # noqa: E402
from harness.backends.backend import ROOT, path_dependency  # noqa: E402
from harness.elf import sizes  # noqa: E402
from harness.generate import messages, render_message  # noqa: E402
from harness.measure import GATE_TARGET, PROFILES, build, elf_path  # noqa: E402
from harness.model import KeyForm  # noqa: E402
from harness.templates import render  # noqa: E402

OUT = Path(__file__).parent / "out"
PRELUDE = """use cbor_static::ErrorKind;
use cbor_static::__private::direct::{Direct, Items, Reader, Writer};

fn roundtrip<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    cbor_static::from_slice::<T>(input).ok().and_then(|value| cbor_static::to_slice(&value, out).ok()).unwrap_or(0)
}
"""
(msg,) = messages(1, "flat")
backend = BACKENDS["cbor-static-array"]
direct = direct_type(msg, KeyForm.ARRAY, False, False)
name = "hook-array-n1"
crate = OUT / name
files = {
	"Cargo.toml": render("Cargo.toml", name=name, dependencies=path_dependency("cbor-static", ROOT / "cbor-static")),
	"src/main.rs": render(
		"main.rs",
		attributes="",
		prelude=PRELUDE,
		items=render_message(backend, msg).replace("#[cbor(array)]", "#[cbor(array, direct)]")
		+ direct[direct.index("impl<'de>") :]
		+ f"fn {msg.fn_name}(input: &[u8], out: &mut [u8]) -> usize {{ roundtrip::<{msg.name}>(input, out) }}\n",
		calls=f"    black_box({msg.fn_name}(input, out));",
	),
}
for relative, content in files.items():
	(crate / relative).parent.mkdir(parents=True, exist_ok=True)
	(crate / relative).write_text(content)
for profile in PROFILES:
	target = ROOT / "target" / "spike" / "hook"
	build(crate, GATE_TARGET, profile, (), target)
	print(f"{name} {profile} flash={sizes(elf_path(target, GATE_TARGET, profile, name)).flash}")
