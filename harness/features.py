"""R-009: every vocabulary feature beyond the harness's is reached through its own ops tables. The
gate ELFs link none of them, a positive control links them all, and each feature's fixed and
per-type flash is its fixture's delta against a reference fixture that lacks only the feature.
"""

import csv
import tomllib
from pathlib import Path
from typing import TYPE_CHECKING, Annotated, Final, NamedTuple

from cyclopts import App, Parameter

from harness.backends.backend import ROOT, path_dependency
from harness.backends.cbor_static import CBOR_STATIC, ROUNDTRIP, roundtrip
from harness.elf import sizes
from harness.measure import CRATES, GATE_TARGET, HARNESS, PROFILES, build, elf_path, write_crate
from harness.model import Message
from harness.templates import render

if TYPE_CHECKING:
	from collections.abc import Sequence

DECODE: Final = "cbor_static::engine::decode"
ENCODE: Final = "cbor_static::engine::encode"
STRICT: Final = "cbor_static::engine::strict"
LEAF: Final = "cbor_static::engine::leaf"
ADMITTED: Final = "cbor_static::engine::admitted"
STRINGS: Final = "cbor_static::engine::strings"
NIGHTLY: Final = "nightly"
HEAPLESS: Final = "heapless"
ALLOC: Final = "alloc"
EMBEDDED_IO: Final = "embedded-io"
HEAP: Final = "cbor_static::engine::heap"
DECODE_ONLY: Final = "decode_only"
MANIFEST: Final = tomllib.loads((ROOT / "cbor-static" / "Cargo.toml").read_text())
FEATURES_DIR: Final = HARNESS / "features"
COUNTS: Final = (1, 8)


class Feature(NamedTuple):
	"""A feature's fixture template, the reference template it differs from only by the feature,
	the ops statics and handlers that implement it, the prelude function its types round-trip
	through, and the cargo features of cbor-static it needs. A cargo feature named after a toolchain
	builds on that toolchain, the feature's reference included.
	"""

	name: str
	template: str
	reference: str
	symbols: tuple[str, ...]
	decoding: str = ROUNDTRIP
	cargo_features: tuple[str, ...] = ()

	@property
	def nightly(self) -> bool:
		"""
		>>> BY_TEMPLATE["f16"].nightly, BY_TEMPLATE["half"].nightly
		(True, False)
		"""
		return NIGHTLY in self.cargo_features


FEATURES: Final = (
	Feature("integer keys", "int_keys", "struct", (f"{DECODE}::map::MAP_INT",)),
	Feature("enum keys (`keys = Label`)", "label_keys", "struct", (f"{DECODE}::map::MAP_INT",)),
	Feature("mixed keys", "mixed_keys", "struct", (f"{DECODE}::map::MAP_MIXED",)),
	Feature(
		"`deny_unknown_fields`, integer keys", "deny_int_keys", "struct", (f"{DECODE}::map::MAP_INT_DENY",)
	),
	Feature("`deny_unknown_fields`, text keys", "deny_text_keys", "struct", (f"{DECODE}::map::MAP_DENY",)),
	Feature(
		"`#[cbor(array)]`", "array_struct", "struct", (f"{DECODE}::array::ARRAY", f"{ENCODE}::array::ARRAY")
	),
	Feature("tuple", "tuple", "struct", (f"{DECODE}::array::ARRAY", f"{ENCODE}::array::ARRAY")),
	Feature("tuple struct", "tuple_struct", "struct", (f"{DECODE}::array::ARRAY", f"{ENCODE}::array::ARRAY")),
	Feature(
		"unit and newtype structs",
		"shapes",
		"struct",
		tuple(f"{LEAF}::{kind}_scalar::<()>" for kind in ("enc", "dec")),
	),
	Feature(
		"`[T; N]`",
		"fixed_array",
		"struct",
		(f"{DECODE}::elements::ELEMENTS", f"{ENCODE}::elements::ELEMENTS"),
	),
	Feature(
		"`Option<nested>`",
		"option_nested",
		"nested",
		(f"{DECODE}::option::OPTION", f"{ENCODE}::option::OPTION"),
	),
	Feature("integer index", "index", "enum", (f"{DECODE}::index::INDEX", f"{ENCODE}::index::INDEX")),
	Feature(
		"CBOR tag",
		"cbor_tag",
		"enum_payloads",
		(f"{DECODE}::cbor_tag::CBOR_TAG", f"{ENCODE}::cbor_tag::CBOR_TAG"),
	),
	Feature(
		"internally tagged",
		"internal",
		"enum_unit_struct",
		(f"{DECODE}::tagged::INTERNAL", f"{ENCODE}::tagged::INTERNAL"),
	),
	Feature(
		"adjacently tagged",
		"adjacent",
		"enum",
		(f"{DECODE}::tagged::ADJACENT", f"{ENCODE}::tagged::ADJACENT"),
	),
	Feature(
		"untagged", "untagged", "enum", (f"{DECODE}::untagged::UNTAGGED", f"{ENCODE}::untagged::UNTAGGED")
	),
	Feature(
		"`Chunks`",
		"chunks",
		"strings",
		(
			"cbor_static::engine::skip::rest_len",
			f"{ENCODE}::chunks::TEXT",
			f"{ENCODE}::chunks::BYTES",
		),
	),
	Feature(
		"`max_len`",
		"max_len",
		"strings",
		(
			f"{ENCODE}::limited::LIMITED",
			"cbor_static::engine::limited::dec_limited::<4, true>",
			"cbor_static::engine::limited::dec_limited::<4, false>",
		),
	),
	Feature(
		"`range`",
		"range",
		"struct",
		(
			f"{ENCODE}::limited::ADMITTED",
			f"{ENCODE}::limited::open_admitted",
			f"{ADMITTED}::admitted::<",
			f"{ADMITTED}::dec_admitted::<",
		),
	),
	Feature(
		"`literal` on `&str`",
		"literal",
		"strings",
		(
			f"{ENCODE}::limited::ADMITTED",
			f"{ENCODE}::limited::open_admitted",
			f"{ADMITTED}::admitted::<",
			f"{ADMITTED}::dec_admitted::<",
		),
	),
	Feature(
		"`literal` on `Option<&str>`",
		"optional_literal",
		"optional_strings",
		(
			f"{ENCODE}::limited::ADMITTED",
			f"{ENCODE}::limited::open_admitted",
			f"{ADMITTED}::admitted::<",
			f"{ADMITTED}::dec_some_admitted::<",
		),
	),
	Feature(
		'`default`, `default = "path"`',
		"default",
		"struct",
		(f"{DECODE}::defaulted::DEFAULTED",),
	),
	Feature(
		"`skip`",
		"skip",
		"struct",
		(f"{LEAF}::ENC_SKIPPED", f"{LEAF}::dec_skipped"),
	),
	Feature(
		"`other`, counted (`Skipped`)",
		"other_skipped",
		"struct",
		(
			f"{DECODE}::map::MAP_OTHER",
			f"{ENCODE}::map::MAP_OTHER",
			"cbor_static::engine::raw::other::count",
		),
	),
	Feature(
		"`other`, integer keys",
		"other_int_keys",
		"int_keys",
		(f"{DECODE}::map::MAP_INT_OTHER", f"{ENCODE}::map::MAP_OTHER"),
	),
	Feature(
		"`other`, mixed keys",
		"other_mixed_keys",
		"mixed_keys",
		(f"{DECODE}::map::MAP_MIXED_OTHER", f"{ENCODE}::map::MAP_OTHER"),
	),
	Feature(
		"`other`, captured (`Vec<RawEntry>`)",
		"other_entries",
		"struct",
		(
			f"{DECODE}::map::MAP_OTHER",
			f"{ENCODE}::map::MAP_OTHER",
			f"{ENCODE}::entries::ENTRIES",
			f"{ENCODE}::entries::refused",
			"cbor_static::engine::raw::other::captured::capture::<4, usize>",
			"cbor_static::engine::raw::other::distinct",
			"cbor_static::engine::raw::other::identity",
			"cbor_static::engine::raw::other::distinct_from",
		),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"`Strict` profile",
		"strict",
		"struct",
		(
			*(f"{STRICT}::{name}" for name in ("STRICT", "head", "order", "bignum", "sorted", "raw", "keys")),
			f"{DECODE}::tagged::claim_tag",
		),
		"roundtrip_strict",
	),
	Feature(
		"8-, 16- and 64-bit integers, `usize`, `isize`",
		"ints",
		"struct",
		tuple(f"{LEAF}::{kind}_scalar::<{ty}>" for kind in ("enc", "dec") for ty in ("u8", "i64")),
	),
	Feature(
		"`Simple` and `Undefined`",
		"simple",
		"struct",
		tuple(
			f"{LEAF}::{kind}_scalar::<cbor_static::simple::{ty}>"
			for kind in ("enc", "dec")
			for ty in ("Simple", "Undefined")
		),
	),
	Feature(
		"`Int`, CDDL's `int`",
		"cddl_int",
		"struct",
		tuple(f"{LEAF}::{kind}_scalar::<cbor_static::int::Int>" for kind in ("enc", "dec")),
	),
	Feature(
		"`F16`",
		"half",
		"struct",
		tuple(f"{LEAF}::{kind}_scalar::<cbor_static::half::F16>" for kind in ("enc", "dec")),
	),
	Feature(
		"`f16` (nightly)",
		"f16",
		"half",
		tuple(f"{LEAF}::{kind}_scalar::<f16>" for kind in ("enc", "dec")),
		cargo_features=(NIGHTLY,),
	),
	Feature(
		"`char`",
		"chars",
		"struct",
		(f"{DECODE}::owned::TEXT", f"{STRINGS}::ENC_CHAR", f"{STRINGS}::DEC_CHAR"),
	),
	Feature(
		"`[u8; N]` under `#[cbor(bytes)]`",
		"byte_array",
		"struct",
		(f"{DECODE}::owned::BYTES", f"{STRINGS}::within::<4>", f"{STRINGS}::exactly::<4>"),
	),
	Feature(
		"heapless `String`",
		"heapless_string",
		"struct",
		(f"{DECODE}::owned::TEXT", f"{STRINGS}::bounded::enc_string::<8, u8>"),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"heapless `Vec<u8>` under `#[cbor(bytes)]`",
		"heapless_bytes",
		"struct",
		(f"{DECODE}::owned::BYTES", f"{STRINGS}::bounded::append_vec::<8, u8>"),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"`Tagged` over any value",
		"tagged",
		"struct",
		(f"{ENCODE}::tag::TAG", f"{LEAF}::dec_tagged::<1, u32>"),
	),
	Feature(
		"`SelfDescribed`",
		"self_described",
		"struct",
		(f"{ENCODE}::tag::TAG", f"{DECODE}::described::SELF_DESCRIBED"),
	),
	Feature(
		"`RawCbor`", "raw", "struct", (f"{DECODE}::raw::RAW", "cbor_static::engine::raw::codec::ENC_RAW")
	),
	Feature(
		"`Embedded<T>`",
		"embedded",
		"struct",
		(
			f"{DECODE}::raw::RAW",
			f"{ENCODE}::embedded::open::<u32>",
			f"{ENCODE}::embedded::next",
			"cbor_static::engine::raw::embedded::store::<u32>",
		),
	),
	Feature(
		"`Wrapped<T>`",
		"wrapped",
		"struct",
		(
			f"{DECODE}::raw::RAW",
			f"{ENCODE}::embedded::open_wrapped::<u32>",
			f"{ENCODE}::embedded::next",
			"cbor_static::engine::raw::embedded::store_wrapped::<u32>",
		),
	),
	Feature(
		"`with = module`",
		"with",
		"struct",
		(
			f"{DECODE}::raw::RAW",
			f"{ENCODE}::stopped::STOPPED",
			"cbor_static::token::window::WINDOW",
			"<cbor_static::token::writer::TokenWriter>::write",
			"<cbor_static::token::Tokens as core::iter::traits::iterator::Iterator>::next",
		),
	),
	Feature(
		"typed hand-off (`Tokens::decode_into`, `TokenWriter::encode`) in `with`",
		"handoff",
		"with",
		(
			"<cbor_static::token::Tokens>::decode_into::<u32>",
			"<cbor_static::token::writer::TokenWriter>::encode::<u32>",
		),
	),
	Feature(
		"`ArrayRef`",
		"array_ref",
		"struct",
		(f"{DECODE}::raw::RAW", "cbor_static::engine::raw::codec::store_array::<u32>"),
	),
	Feature(
		"`MapRef`",
		"map_ref",
		"struct",
		(f"{DECODE}::raw::RAW", "cbor_static::engine::raw::codec::store_map::<u8, u32>"),
	),
	Feature(
		"heapless `Vec`",
		"heapless_vec",
		"struct",
		(f"{DECODE}::seq::SEQ", f"{ENCODE}::seq::SEQ"),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"heapless `LinearMap`",
		"heapless_map",
		"struct",
		(f"{DECODE}::linear_map::LINEAR_MAP", f"{ENCODE}::linear_map::LINEAR_MAP"),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"alloc `Vec`",
		"alloc_vec",
		"struct",
		(f"{DECODE}::heap::SEQ", f"{ENCODE}::seq::SEQ", f"{HEAP}::at::<u32>"),
		cargo_features=(ALLOC,),
	),
	Feature(
		"alloc `String`",
		"alloc_string",
		"struct",
		(f"{DECODE}::heap::TEXT", f"{STRINGS}::enc_text::<alloc::string::String>", f"{HEAP}::append_text"),
		cargo_features=(ALLOC,),
	),
	Feature(
		"alloc `Vec<u8>` under `#[cbor(bytes)]`",
		"alloc_bytes",
		"struct",
		(f"{DECODE}::heap::BYTES", f"{STRINGS}::enc_view::<alloc::vec::Vec<u8>>"),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`Box`",
		"alloc_box",
		"struct",
		(
			f"{DECODE}::heap::BOXED",
			*(f"{HEAP}::{name}::<u32>" for name in ("allocate", "release", "unboxed")),
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`Bounded`",
		"alloc_bounded",
		"struct",
		(
			f"{ENCODE}::limited::LIMITED",
			f"{DECODE}::heap::text_limited::<8>",
			f"{HEAP}::append_text_limited::<8>",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`max_len` on alloc `Vec` and bytes",
		"alloc_max_len",
		"struct",
		(
			f"{DECODE}::heap::element_limited::<4>",
			f"{DECODE}::heap::bytes_limited::<4>",
			f"{HEAP}::at_limited::<u32, 4>",
			f"{HEAP}::append_bytes_limited::<4>",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`other`, captured (alloc `Vec<RawEntry>`)",
		"alloc_other_entries",
		"struct",
		(
			f"{DECODE}::map::MAP_OTHER",
			f"{ENCODE}::map::MAP_OTHER",
			f"{ENCODE}::entries::ENTRIES",
			f"{ENCODE}::entries::refused",
			"cbor_static::engine::raw::other::allocated::capture",
			"cbor_static::engine::raw::other::distinct",
			"cbor_static::engine::raw::other::identity",
			"cbor_static::engine::raw::other::distinct_from",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"alloc `BTreeMap`",
		"btree_map",
		"struct",
		(
			f"{DECODE}::heap::BTREE_MAP",
			f"{ENCODE}::btree::BTREE_MAP",
			*(f"{HEAP}::{name}::<u8, u32>" for name in ("settle", "after", "entry", "len_of", "assemble")),
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"alloc `BTreeMap`, decode-only",
		"btree_map_decode",
		"struct_decode",
		(f"{DECODE}::heap::BTREE_MAP",),
		DECODE_ONLY,
		(ALLOC,),
	),
	Feature(
		"`max_len` on alloc `BTreeMap`",
		"btree_max_len",
		"struct",
		(f"{DECODE}::heap::map_entry_limited::<4>", f"{HEAP}::at_limited::<(u8, u32), 4>"),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`embedded-io` `to_writer` and `from_reader`",
		"embedded_io",
		"struct",
		tuple(f"cbor_static::streams::{name}::<!>" for name in ("drained", "filled")),
		"roundtrip_embedded_io",
		(EMBEDDED_IO,),
	),
	Feature(
		"heapless `LinearMap`, decode-only",
		"heapless_map_decode",
		"struct_decode",
		(f"{DECODE}::linear_map::LINEAR_MAP",),
		DECODE_ONLY,
		(HEAPLESS,),
	),
)
REFERENCE_DECODINGS: Final = {"struct_decode": DECODE_ONLY}
BY_TEMPLATE: Final = {feature.template: feature for feature in FEATURES}


class Cost(NamedTuple):
	feature: str
	profile: str
	fixed: int
	per_type: float


app = App(help=__doc__)


@app.default
def main(feature: Annotated[str, Parameter(choices=tuple(BY_TEMPLATE))]) -> int:
	costs = [cost(BY_TEMPLATE[feature], profile) for profile in PROFILES]
	FEATURES_DIR.mkdir(parents=True, exist_ok=True)
	with (FEATURES_DIR / f"{feature}.csv").open("w", newline="") as handle:
		writer = csv.writer(handle)
		writer.writerow(Cost._fields)
		writer.writerows(costs)
	for row in costs:
		print(row)
	return 0


def cost(feature: Feature, profile: str) -> Cost:
	"""The feature's fixed flash at N=1 and its per-type flash from N=1 to N=8, both as deltas
	against the reference.
	"""
	fixed, at_eight = (
		flash(feature.template, count, feature, profile) - flash(feature.reference, count, feature, profile)
		for count in COUNTS
	)
	return Cost(feature.name, profile, fixed, (at_eight - fixed) / (COUNTS[1] - COUNTS[0]))


def flash(template: str, count: int, feature: Feature, profile: str) -> int:
	"""Flash of a firmware round-tripping `count` types made from `template`, built as `feature`'s."""
	return sizes(
		fixture(
			fixture_name(template, count),
			(template,) * count,
			feature.template,
			profile,
			feature.cargo_features,
		)
	).flash


def decoding(template: str) -> str:
	"""
	>>> decoding("strict"), decoding("struct"), decoding("struct_decode")
	('roundtrip_strict', 'roundtrip', 'decode_only')
	"""
	return (
		BY_TEMPLATE[template].decoding
		if template in BY_TEMPLATE
		else REFERENCE_DECODINGS.get(template, ROUNDTRIP)
	)


def fixture_name(template: str, count: int) -> str:
	return f"r009-{template}-n{count}"


def built(excluded: frozenset[str] = frozenset()) -> tuple[Path, ...]:
	"""The ELFs `cost` built for every feature but the `excluded` templates, and its reference, where
	a run built them.
	"""
	return tuple(
		filter(
			Path.is_file,
			(
				elf_path(FEATURES_DIR / feature.template, GATE_TARGET, profile, fixture_name(template, count))
				for feature in FEATURES
				if feature.template not in excluded
				for template in (feature.template, feature.reference)
				for count in COUNTS
				for profile in PROFILES
			),
		)
	)


def fixture(
	name: str, templates: Sequence[str], cell: str, profile: str, cargo_features: tuple[str, ...] = ()
) -> Path:
	"""Builds a firmware whose type `T{i}` comes from `templates[i]`, with `cargo_features` of
	cbor-static; returns its ELF.
	"""
	target_dir = FEATURES_DIR / cell
	build(
		write_crate(
			CRATES / "features" / cell / name,
			{
				"Cargo.toml": render("Cargo.toml", name=name, dependencies=dependencies(cargo_features)),
				**pinned(cargo_features),
				"src/main.rs": render(
					"main.rs",
					attributes="#![feature(f16)]" if NIGHTLY in cargo_features else "",
					prelude=CBOR_STATIC.prelude
					+ (render("allocator.rs") if ALLOC in cargo_features else "")
					+ (render("embedded_io.rs") if EMBEDDED_IO in cargo_features else ""),
					items="\n".join(
						render(f"features/{template}.rs", i=str(index), **positional_fields(index))
						+ "\n"
						+ roundtrip(Message(f"T{index}", ()), decoding(template))
						for index, template in enumerate(templates)
					),
					calls="\n".join(
						f"    black_box(roundtrip_t{index}(input, out));" for index in range(len(templates))
					),
				),
			},
		),
		GATE_TARGET,
		profile,
		(),
		target_dir,
	)
	return elf_path(target_dir, GATE_TARGET, profile, name)


def positional_fields(index: int) -> dict[str, str]:
	"""Field types ``f0``, ``f1`` and ``f2`` for template type ``index``, one bit of it each, with type 0
	shaped as the ``struct`` reference's fields. Positional types carry no names, so this is what
	keeps their descriptors from merging across a fixture's types.

	>>> positional_fields(0)
	{'f0': 'u32', 'f1': 'u32', 'f2': 'Option<u32>'}
	>>> positional_fields(5)
	{'f0': 'Option<u32>', 'f1': 'u32', 'f2': 'u32'}
	>>> len({tuple(positional_fields(index).values()) for index in range(COUNTS[-1])}) == COUNTS[-1]
	True
	"""
	return {f"f{bit}": "Option<u32>" if (index >> bit & 1) != (bit == 2) else "u32" for bit in range(3)}


def dependencies(cargo_features: tuple[str, ...]) -> str:
	"""cbor-static with `cargo_features`, and each crate they enable at cbor-static's own version of
	it, so the firmware can name its types.

	>>> print(dependencies((HEAPLESS,)).splitlines()[1])
	heapless = { version = "0.9.3", default-features = false }
	"""
	return "\n".join(
		(
			path_dependency("cbor-static", ROOT / "cbor-static", cargo_features),
			*(
				f'{crate} = {{ version = "{MANIFEST["dependencies"][crate]["version"]}", default-features = false }}'
				for crate in (
					enabled.removeprefix("dep:")
					for feature in cargo_features
					for enabled in MANIFEST["features"][feature]
					if enabled.startswith("dep:")
				)
			),
		)
	)


def pinned(cargo_features: tuple[str, ...]) -> dict[str, str]:
	"""The `rust-toolchain.toml` that selects the nightly toolchain, for a crate that needs it.

	>>> pinned(()), pinned((NIGHTLY,)) == nightly_pin()
	({}, True)
	"""
	return nightly_pin() if NIGHTLY in cargo_features else {}


def nightly_pin() -> dict[str, str]:
	"""The pinned nightly's `rust-toolchain.toml`, for a crate: the toolchain proxy takes the one
	nearest the crate.

	>>> "channel" in nightly_pin()["rust-toolchain.toml"]
	True
	"""
	return {"rust-toolchain.toml": (ROOT / NIGHTLY / "rust-toolchain.toml").read_text()}


def load() -> list[Cost]:
	return [
		Cost(row["feature"], row["profile"], int(row["fixed"]), float(row["per_type"]))
		for feature in FEATURES
		for row in csv.DictReader((FEATURES_DIR / f"{feature.template}.csv").read_text().splitlines())
	]


if __name__ == "__main__":
	app()
