"""Firmware whose types derive `Encode` alone, and which only encodes, links none of the
decoder. A control whose types derive `Cbor`, and which decodes strictly too, links every part of it,
so the check cannot pass blind.
"""

import sys
from typing import TYPE_CHECKING, Final, NamedTuple

from harness import markdown
from harness.feature_rows import HEAPLESS
from harness.features import dependencies
from harness.markdown import Column
from harness.measure import CRATES, GATE_TARGET, HARNESS, build, elf_path, write_crate
from harness.symbols import matched, names
from harness.templates import render

if TYPE_CHECKING:
	from collections.abc import Sequence
	from pathlib import Path

DECODER: Final = (
	"cbor_static::engine::decode::",
	"cbor_static::engine::leaf::dec_",
	"cbor_static::engine::strict::",
	"cbor_static::engine::skip::",
	"<cbor_static::engine::input::Carry>",
	"<cbor_static::engine::input::Input>::take_head",
	"cbor_static::engine::text::",
	"cbor_static::engine::raw::codec::store_",
	"cbor_static::engine::capacity::at",
	"cbor_static::engine::capacity::assemble",
	"cbor_static::engine::strings::DEC_",
	"cbor_static::direct::map::",
	"cbor_static::direct::read::",
	"cbor_static::wire::parse",
)


class Direction(NamedTuple):
	"""A firmware's derive and what its entry point does."""

	name: str
	derive: str
	calls: str


ENCODE_ONLY: Final = Direction(
	"encode-only",
	"cbor_static::Encode",
	"    let value: &Message = unsafe { &*(black_box(0x2000_2000usize) as *const Message) };\n"
	"    black_box(cbor_static::to_slice(value, out).ok());\n"
	"    let settings: &Settings = unsafe { &*(black_box(0x2000_3000usize) as *const Settings) };\n"
	"    black_box(cbor_static::to_slice(settings, out).ok());",
)
CONTROL: Final = Direction(
	"encode-decode-control",
	"cbor_static::Cbor",
	"    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };\n"
	"    let mut slot = core::mem::MaybeUninit::<Message>::uninit();\n"
	"    if let Ok(value) = cbor_static::decode_strict_into(input, &mut slot) {\n"
	"        black_box(cbor_static::to_slice(&*value, out).ok());\n"
	"    }\n"
	"    if let Ok(settings) = cbor_static::from_slice::<Settings>(input) {\n"
	"        black_box(cbor_static::to_slice(&settings, out).ok());\n"
	"    }",
)


def main() -> int:
	leaked = matched(names(firmware(ENCODE_ONLY)), DECODER)
	unlinked = sorted(set(DECODER) - set(matched(names(firmware(CONTROL)), DECODER)))
	passed = not leaked and not unlinked
	text = "\n".join(
		(
			f"## Encode-only firmware links no decoder: {'PASS' if passed else 'FAIL'}",
			"",
			table(leaked, unlinked),
		)
	)
	(HARNESS / "encode_only.md").write_text(text + "\n")
	print(text)
	return 0 if passed else 1


def table(leaked: Sequence[str], unlinked: Sequence[str]) -> str:
	"""
	>>> print(table((), ()))
	| check | result |
	|---|---|
	| 14 decoder symbol patterns in the encode-only firmware | none ✅ |
	| the same in the control, which also decodes | all 14 ✅ |
	>>> print(table(("dec_u32", "Decoder"), ["dec_map"]))
	| check | result |
	|---|---|
	| 14 decoder symbol patterns in the encode-only firmware | dec_u32, Decoder |
	| the same in the control, which also decodes | missing dec_map |
	"""
	return markdown.table(
		(Column("check"), Column("result")),
		(
			(
				f"{len(DECODER)} decoder symbol patterns in the encode-only firmware",
				", ".join(leaked) or "none ✅",
			),
			(
				"the same in the control, which also decodes",
				"missing " + ", ".join(unlinked) if unlinked else f"all {len(DECODER)} ✅",
			),
		),
	)


def firmware(direction: Direction) -> Path:
	build(
		write_crate(
			CRATES / direction.name,
			{
				"Cargo.toml": render(
					"Cargo.toml", name=direction.name, dependencies=dependencies((HEAPLESS,))
				),
				"src/main.rs": render("directions.rs", derive=direction.derive, calls=direction.calls),
			},
		),
		GATE_TARGET,
		"release",
		(),
		HARNESS / ENCODE_ONLY.name,
	)
	return elf_path(HARNESS / ENCODE_ONLY.name, GATE_TARGET, "release", direction.name)


if __name__ == "__main__":
	sys.exit(main())
