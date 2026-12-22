"""Symbol checks: the engine machinery is linked into every gate ELF, and a scalars-only firmware
links no float, tag, bignum or string handlers while a positive control links them all.
"""

import sys
from typing import TYPE_CHECKING, Final

from harness import markdown
from harness.backends.backend import ROOT
from harness.backends.cbor_static import CBOR_STATIC, dependency
from harness.elf import symbols
from harness.gate import load
from harness.markdown import Column
from harness.measure import CRATES, GATE_TARGET, HARNESS, build, elf_path, measured_elf, write_crate
from harness.templates import render

if TYPE_CHECKING:
	from collections.abc import Sequence
	from pathlib import Path

MACHINERY: Final = (
	"cbor_static::engine::encode::resume",
	"cbor_static::engine::decode::feed",
	"cbor_static::engine::decode::drop_initialized",
	"cbor_static::engine::decode::map::drop",
	"<cbor_static::engine::skip::Skip>::on_header",
	"<cbor_static::engine::input::Carry>::header",
	"<cbor_static::engine::pending::Pending>::drain",
	"<cbor_static::engine::text::KeyMatch>::feed",
	"<cbor_static::engine::text::Utf8>::feed",
)
OPTIONAL_KINDS: Final = (
	"enc_scalar::<f32>",
	"dec_scalar::<f32>",
	"enc_scalar::<f64>",
	"dec_scalar::<f64>",
	"encode::tag::open",
	"dec_tagged",
	"enc_u128",
	"dec_u128",
	"enc_i128",
	"dec_i128",
)
FIXTURES: Final = {
	"scalars": "pub a: u32, pub b: u64, pub c: i32, pub d: bool, "
	'#[serde(skip_serializing_if = "Option::is_none")] pub e: Option<u32>,',
	"numbers": "pub f: f64, pub g: f32, pub t: cbor_static::Tagged<1, u64>, pub h: u128, pub i: i128,",
}


def machinery() -> int:
	rows = [m for m in load() if m.backend == CBOR_STATIC.name and m.target == GATE_TARGET]
	failures = [
		f"{measured_elf(m).name} ({m.profile}) lacks "
		f"{', '.join(sorted(set(MACHINERY) - set(matched(names(measured_elf(m)), MACHINERY))))}"
		for m in rows
		if len(matched(names(measured_elf(m)), MACHINERY)) < len(MACHINERY)
	]
	print("\n".join(failures) or f"machinery present in all {len(rows)} gate ELFs: {', '.join(MACHINERY)}")
	return 1 if failures or not rows else 0


def fixtures() -> int:
	scalars, numbers = names(fixture("scalars")), names(fixture("numbers"))
	forbidden = matched(
		scalars, (*OPTIONAL_KINDS, "enc_str", "dec_str", "enc_bytes", "dec_bytes", "core::fmt")
	)
	absent = sorted(set(OPTIONAL_KINDS) - set(matched(numbers, OPTIONAL_KINDS)))
	text = fixtures_table(forbidden, absent)
	(HARNESS / "fixtures.md").write_text(text + "\n")
	print(text)
	return 1 if forbidden or absent else 0


def fixtures_table(forbidden: Sequence[str], absent: Sequence[str]) -> str:
	"""
	>>> print(fixtures_table((), ()))
	| fixture | check | result |
	|---|---|---|
	| scalars-only | no float, tag, bignum, str/bytes or core::fmt symbols | none ✅ |
	| numbers (positive control) | every float, tag and bignum handler linked | all ✅ |
	>>> print(fixtures_table(("enc_str", "core::fmt"), ["dec_half"]))
	| fixture | check | result |
	|---|---|---|
	| scalars-only | no float, tag, bignum, str/bytes or core::fmt symbols | enc_str, core::fmt |
	| numbers (positive control) | every float, tag and bignum handler linked | dec_half |
	"""
	return markdown.table(
		(Column("fixture"), Column("check"), Column("result")),
		(
			(
				"scalars-only",
				"no float, tag, bignum, str/bytes or core::fmt symbols",
				", ".join(forbidden) or "none ✅",
			),
			(
				"numbers (positive control)",
				"every float, tag and bignum handler linked",
				", ".join(absent) or "all ✅",
			),
		),
	)


def fixture(name: str, target: str = GATE_TARGET) -> Path:
	crate = write_crate(
		CRATES / f"fixture-{name}",
		{
			"Cargo.toml": render(
				"Cargo.toml",
				name=f"fixture-{name}",
				dependencies=dependency(),
			),
			"src/main.rs": render("fixture.rs", fields=FIXTURES[name]),
		},
	)
	build(crate, target, "release", (), HARNESS / "fixtures")
	return elf_path(HARNESS / "fixtures", target, "release", f"fixture-{name}")


def matched(names: frozenset[str], patterns: tuple[str, ...]) -> tuple[str, ...]:
	"""
	>>> matched(frozenset({"a::enc_tagged::<1, u64>", "b::feed"}), ("enc_tagged", "dec_tagged"))
	('enc_tagged',)
	"""
	return tuple(pattern for pattern in patterns if any(pattern in name for name in names))


def linked(names: frozenset[str], anchors: frozenset[str]) -> frozenset[str]:
	"""The anchors among `names`: each by its name, one ending `::<` by any instantiation, or one naming a
	type and ending `<` by any symbol that names an instance of it.

	>>> sorted(linked(frozenset({"a::f::<u8, X>", "b::G"}), frozenset({"a::f::<", "b::G", "c::H"})))
	['a::f::<', 'b::G']
	>>> sorted(linked(frozenset({"a::fx::<u8>"}), frozenset({"a::f::<"})))
	[]
	>>> sorted(linked(frozenset({"a::f::<0, b::T<4>>"}), frozenset({"b::T<", "b::T::<", "b::U<"})))
	['b::T<']
	"""
	return frozenset(
		anchor
		for anchor in anchors
		if anchor in names
		or (anchor.endswith("::<") and any(name.startswith(anchor) for name in names))
		or (anchor.endswith("<") and not anchor.endswith("::<") and any(anchor in name for name in names))
	)


def names(elf: Path) -> frozenset[str]:
	return frozenset(symbol.name for symbol in symbols(ROOT, elf))


if __name__ == "__main__":
	sys.exit({"machinery": machinery, "fixtures": fixtures}[sys.argv[1]]())
