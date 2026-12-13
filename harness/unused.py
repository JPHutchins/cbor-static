"""Zero when unused (R-009 criterion 2, R-134): no gate ELF links the anchors of any optional
code, and a control firmware that uses that code links them all.
"""

import sys
from functools import partial
from typing import TYPE_CHECKING, Final, NamedTuple

from harness import markdown
from harness.backends.backend import serde_bytes_dependency, serde_dependency
from harness.backends.cbor_static import VARIANTS, dependency
from harness.backends.cbor_static_serde import CBOR_STATIC_SERDE
from harness.feature_rows import ALLOC, BY_TEMPLATE, FEATURES
from harness.features import fixture, fixture_name
from harness.gate import load
from harness.markdown import Column
from harness.measure import (
	CRATES,
	GATE_TARGET,
	HARNESS,
	build,
	elf_label,
	elf_path,
	measured_elf,
	write_crate,
)
from harness.symbols import linked, names
from harness.templates import render

if TYPE_CHECKING:
	from collections.abc import Callable
	from pathlib import Path

CONTROL: Final = "r009-positive-control"
TOKENS: Final = "tokens-control"
ALLOCATING: Final = "allocating-control"
SERDE: Final = "serde-control"
SERDE_TEXT: Final = "serde-text-control"
SERDE_STRICT: Final = "serde-strict-control"
SERDE_ALLOCATING: Final = "serde-allocating-control"


class Anchored(NamedTuple):
	"""Optional code, the symbols that show it is linked, a control firmware that uses it, and the
	firmwares beyond the gate ELFs, named in `absent_where`, that must not link it.
	"""

	what: str
	symbols: frozenset[str]
	control: str
	build: Callable[[], Path]
	absent_where: str = ""
	absent_from: tuple[Callable[[], Path], ...] = ()


class Found(NamedTuple):
	anchored: Anchored
	leaked: tuple[str, ...]
	unlinked: tuple[str, ...]


class Unused(NamedTuple):
	gate_elfs: int
	found: tuple[Found, ...]

	@property
	def passed(self) -> bool:
		"""
		>>> Unused(72, (Found(ANCHORED[0], (), ()),)).passed
		True
		>>> Unused(0, (Found(ANCHORED[0], (), ()),)).passed
		False
		>>> Unused(72, (Found(ANCHORED[1], ("release/n1: a",), ()),)).passed
		False
		"""
		return bool(self.gate_elfs) and not any(found.leaked or found.unlinked for found in self.found)

	def table(self) -> str:
		"""
		>>> from pathlib import Path
		>>> x = Anchored("x handlers", frozenset({"a", "b"}), "the x control", Path, " or the y firmware")
		>>> print(Unused(72, (Found(x, (), ()), Found(x._replace(absent_where=""), ("release/n1: a",), ("b",)))).table())
		| check | result |
		|---|---|
		| 2 x handlers in the 72 gate ELFs or the y firmware | none ✅ |
		| the same in the x control | all 2 ✅ |
		| 2 x handlers in the 72 gate ELFs | release/n1: a |
		| the same in the x control | missing b |
		"""
		return markdown.table(
			(Column("check"), Column("result")),
			(
				row
				for found in self.found
				for row in (
					(
						f"{len(found.anchored.symbols)} {found.anchored.what} in the {self.gate_elfs} gate ELFs{found.anchored.absent_where}",
						", ".join(found.leaked) or "none ✅",
					),
					(
						f"the same in {found.anchored.control}",
						"missing " + ", ".join(found.unlinked)
						if found.unlinked
						else f"all {len(found.anchored.symbols)} ✅",
					),
				)
			),
		)


def main() -> int:
	found = check()
	text = f"## Zero when unused: {'PASS' if found.passed else 'FAIL'}\n\n{found.table()}"
	(HARNESS / "unused.md").write_text(text + "\n")
	print(text)
	return 0 if found.passed else 1


def check() -> Unused:
	gate_elfs = gate()
	return Unused(
		len(gate_elfs),
		tuple(
			Found(
				anchored,
				tuple(
					sorted(
						{
							f"{elf_label(elf)}: {symbol}"
							for elf in (*gate_elfs, *(build() for build in anchored.absent_from))
							for symbol in linked(names(elf), anchored.symbols)
						}
					)
				),
				tuple(sorted(anchored.symbols - linked(names(anchored.build()), anchored.symbols))),
			)
			for anchored in ANCHORED
		),
	)


def gate(targets: tuple[str, ...] = (GATE_TARGET,)) -> tuple[Path, ...]:
	"""Every swept cbor-static ELF of `targets`."""
	return tuple(
		measured_elf(m)
		for m in load()
		if m.backend in {variant.name for variant in VARIANTS} and m.target in targets
	)


def control(nightly: bool, excluded: frozenset[str] = frozenset()) -> Path:
	"""One firmware of every feature that builds on the stable toolchain, or on nightly, but the
	`excluded` templates.

	>>> control_name(nightly=True, excluded=frozenset()), control_name(False, frozenset({"b", "a"}))
	('r009-positive-control-nightly', 'r009-positive-control-without-a-b')
	"""
	features = tuple(
		feature for feature in FEATURES if feature.nightly == nightly and feature.template not in excluded
	)
	name = control_name(nightly, excluded)
	return fixture(
		name,
		tuple(feature.template for feature in features),
		name.replace(CONTROL, "positive"),
		"release",
		tuple(sorted({cargo for feature in features for cargo in feature.cargo_features})),
	)


def control_name(nightly: bool, excluded: frozenset[str]) -> str:
	return "-".join(
		(CONTROL, *(("nightly",) if nightly else ()), *(("without", *sorted(excluded)) if excluded else ()))
	)


def tokens() -> Path:
	build(
		write_crate(
			CRATES / TOKENS,
			{
				"Cargo.toml": render(
					"Cargo.toml",
					name=TOKENS,
					dependencies=dependency(),
				),
				"src/main.rs": render("tokens.rs"),
			},
		),
		GATE_TARGET,
		"release",
		(),
		HARNESS / TOKENS,
	)
	return elf_path(HARNESS / TOKENS, GATE_TARGET, "release", TOKENS)


def serde(profile: str = "release") -> Path:
	"""A firmware that decodes and encodes every shape of serde's data model through cbor-static."""
	return serde_firmware(SERDE, "serde.rs", CBOR_STATIC_SERDE.dependencies(), profile)


def serde_text(profile: str = "release") -> Path:
	"""A firmware that writes text through serde's `collect_str`, which formats with `core::fmt`."""
	return serde_firmware(SERDE_TEXT, "serde_text.rs", CBOR_STATIC_SERDE.dependencies(), profile)


def serde_strict(profile: str = "release") -> Path:
	"""A firmware that decodes through `Deserializer::new_strict`."""
	return serde_firmware(SERDE_STRICT, "serde_strict.rs", CBOR_STATIC_SERDE.dependencies(), profile)


def serde_allocating(profile: str = "release") -> Path:
	"""A firmware that decodes owned strings, buffered forms and `flatten` with `alloc`, and encodes
	them back with `to_vec`, as the native `allocating` firmware does (#5 Q9).
	"""
	return serde_firmware(
		SERDE_ALLOCATING,
		"serde_allocating.rs",
		"\n".join(
			map(str, (dependency("serde", ALLOC), serde_dependency(ALLOC), serde_bytes_dependency(ALLOC)))
		),
		profile,
	)


def serde_firmware(name: str, template: str, dependencies: str, profile: str) -> Path:
	"""The firmware `template` builds over cbor-static's serde layer, as the crate `name`."""
	build(
		write_crate(
			CRATES / name,
			{
				"Cargo.toml": render("Cargo.toml", name=name, dependencies=dependencies),
				"src/main.rs": render(template, allocator=render("allocator.rs")),
			},
		),
		GATE_TARGET,
		profile,
		(),
		HARNESS / name,
	)
	return elf_path(HARNESS / name, GATE_TARGET, profile, name)


def allocating() -> Path:
	"""A firmware that decodes every alloc type and encodes it back with `to_vec` and `to_vec_in`."""
	build(
		write_crate(
			CRATES / ALLOCATING,
			{
				"Cargo.toml": render(
					"Cargo.toml",
					name=ALLOCATING,
					dependencies=dependency(ALLOC),
				),
				"src/main.rs": render("allocating.rs", allocator=render("allocator.rs")),
			},
		),
		GATE_TARGET,
		"release",
		(),
		HARNESS / ALLOCATING,
	)
	return elf_path(HARNESS / ALLOCATING, GATE_TARGET, "release", ALLOCATING)


def alone(template: str) -> Path:
	"""The feature firmware that round-trips one type of `template`."""
	return fixture(
		fixture_name(template, 1), (template,), template, "release", BY_TEMPLATE[template].cargo_features
	)


ANCHORED: Final = (
	*(
		Anchored(
			f"{'nightly ' if nightly else ''}feature ops statics and handlers",
			frozenset(
				symbol for feature in FEATURES if feature.nightly == nightly for symbol in feature.symbols
			),
			f"one positive-control ELF of every {'nightly' if nightly else 'stable'} feature",
			partial(control, nightly=nightly),
		)
		for nightly in (False, True)
	),
	Anchored(
		"token API functions",
		frozenset(
			{
				"<cbor_static::token::Tokens as core::iter::traits::iterator::Iterator>::next",
				"<cbor_static::token::writer::TokenWriter>::write",
			}
		),
		"a firmware that copies tokens from Tokens to a TokenWriter",
		tokens,
	),
	Anchored(
		"serde layer functions",
		frozenset(
			{
				*(
					f"<cbor_static::serde::de::Deserializer>::{name}"
					for name in (
						"boolean",
						"bytes",
						"character",
						"chunk",
						"digits",
						"double",
						"identifier",
						"ignored",
						"leave",
						"leave_variant",
						"left",
						"more",
						"next_any",
						"next_key",
						"null",
						"open_array",
						"open_map",
						"open_variant",
						"ordered",
						"past_head",
						"refused",
						"rest",
						"single",
						"text",
						"token",
						"took_null",
						"unit_variant_next",
						"variant_form",
						"variant_name",
						"wide_signed",
						"wide_unsigned",
						"with_depth_limit",
					)
				),
				*(
					f"<cbor_static::serde::ser::Serializer>::{name}"
					for name in (
						"bignum",
						"close",
						"close_declared",
						"compound",
						"counted",
						"head",
						"named",
						"open",
						"patch",
						"put",
						"signed",
						"text",
						"variant",
					)
				),
				"<cbor_static::serde::error::Error>::reported",
				"<cbor_static::serde::ser::compound::Compound>::close",
				"<cbor_static::serde::ser::compound::Compound>::close_declared",
				"<cbor_static::serde::de::read::strings::Digits>::step",
				*(f"<cbor_static::token::Tokens>::{name}" for name in ("head_end", "initial", "skip_owing")),
			}
		),
		"a firmware that decodes and encodes every shape of serde's data model",
		serde,
		" or in the token-only firmware",
		(tokens,),
	),
	Anchored(
		"serde text of unknown length",
		frozenset(
			{
				"<cbor_static::serde::ser::Serializer>::formatted",
				"<cbor_static::serde::ser::backpatch::Text as core::fmt::Write>::write_str",
			}
		),
		"a firmware that writes a number as text through `collect_str`",
		serde_text,
		" or in the token-only or serde firmware",
		(tokens, serde),
	),
	Anchored(
		"serde string assembly",
		frozenset({"<cbor_static::serde::de::Deserializer>::assembled"}),
		"a firmware that decodes owned strings and buffered forms with `alloc`",
		serde_allocating,
		" or in the token-only or serde firmware",
		(tokens, serde),
	),
	Anchored(
		"serde Strict checks",
		frozenset(
			{
				"cbor_static::serde::de::strict::STRICT",
				"cbor_static::serde::de::strict::order",
			}
		),
		"a firmware that decodes through `Deserializer::new_strict`",
		serde_strict,
		" or in the token-only or serde firmware",
		(tokens, serde),
	),
	Anchored(
		"`with` window functions",
		frozenset(
			{
				"cbor_static::token::window::WINDOW",
				"cbor_static::token::window::write",
				"cbor_static::token::window::owe",
				"cbor_static::token::window::put",
			}
		),
		"one positive-control ELF of every stable feature",
		partial(control, nightly=False),
		" or in the token-only firmware",
		(tokens,),
	),
	Anchored(
		"`max_len` checks",
		frozenset(
			{
				"cbor_static::engine::encode::limited::LIMITED",
				"cbor_static::engine::limited::dec_limited::<",
				"cbor_static::engine::heap::at_limited::<",
				"cbor_static::engine::decode::heap::element_limited::<",
				"cbor_static::engine::decode::heap::map_entry_limited::<",
			}
		),
		"one positive-control ELF of every stable feature",
		partial(control, nightly=False),
		" or in a `min_len`-only firmware",
		(partial(alone, "min_len"), partial(alone, "alloc_min_len"), partial(alone, "btree_min_len")),
	),
)


if __name__ == "__main__":
	sys.exit(main())
