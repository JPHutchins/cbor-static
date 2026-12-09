"""Probe for 4.4c, never merged: the full-Error equivalence crate over harness.generate's flat array types.

Usage: PYTHONPATH=. uv run python spike/direct/probe/gen.py
"""

from pathlib import Path
from typing import Final

from harness.backends import BACKENDS
from harness.backends.backend import ROOT, path_dependency
from harness.generate import messages, render_message
from harness.templates import render
from harness.values import value

HERE: Final = Path(__file__).parent
OUT: Final = HERE.parent / "out" / "probe"
VARIANTS: Final = 3
BACKEND: Final = BACKENDS["cbor-static-array"]


def main() -> None:
	generated = messages(32, "flat")
	types = "\n".join(
		render_message(BACKEND, m).replace(BACKEND.struct_attrs, BACKEND.struct_attrs + "\n#[derive(Debug)]")
		for m in generated
	)
	tests = "\n".join(
		f"#[test]\nfn {m.name.lower()}() {{\n"
		f"    let values = [{', '.join(value(m, variant, 'types') for variant in range(VARIANTS))}];\n"
		f"    common::check(&values.map(|v| common::encoded(&v)), common::Form::Array, |bytes: &[u8]| common::same::<types::{m.name}>(bytes));\n"
		"}\n"
		for m in generated
	)
	files = {
		"Cargo.toml": render(
			"Cargo.toml", name="direct-probe", dependencies=path_dependency("cbor-static", ROOT / "cbor-static")
		),
		"src/lib.rs": "",
		"tests/common.rs": (HERE / "common.rs").read_text(),
		"tests/array.rs": f"#![allow(dead_code, clippy::all)]\nmod common;\n\nmod types {{\n{types}\n}}\n\n{tests}",
	}
	for relative, content in files.items():
		(OUT / relative).parent.mkdir(parents=True, exist_ok=True)
		(OUT / relative).write_text(content)


if __name__ == "__main__":
	main()
