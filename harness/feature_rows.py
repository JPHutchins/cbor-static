"""The vocabulary features, each a fixture template, the reference template it differs from only
by the feature, and the symbols that show it is linked.
"""

from typing import Final, NamedTuple

from harness.backends.cbor_static import ROUNDTRIP

DECODE: Final = "cbor_static::engine::decode"
ENCODE: Final = "cbor_static::engine::encode"
STRICT: Final = "cbor_static::engine::strict"
LEAF: Final = "cbor_static::engine::leaf"
ADMITTED: Final = "cbor_static::engine::admitted"
STRINGS: Final = "cbor_static::engine::strings"
LEAST: Final = "cbor_static::engine::least"
OTHER_WITHIN: Final = "cbor_static::engine::raw::other_within"
NIGHTLY: Final = "nightly"
HEAPLESS: Final = "heapless"
ALLOC: Final = "alloc"
EMBEDDED_IO: Final = "embedded-io"
HEAP: Final = "cbor_static::engine::heap"
GLOBAL: Final = "alloc::alloc::Global"
BOUND: Final = "cbor_static::engine::limited"
DECODE_ONLY: Final = "decode_only"
ROUNDTRIP_SEQUENCE: Final = "roundtrip_sequence"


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


def cargo_set(cargo_features: tuple[str, ...]) -> str:
	"""A name for a set of cargo features, whatever their order.

	>>> cargo_set(()), cargo_set((HEAPLESS, ALLOC))
	('none', 'alloc-heapless')
	"""
	return "-".join(sorted(cargo_features)) or "none"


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
	Feature(
		"`skip_serializing_if` in `#[cbor(array)]` (element count)",
		"counted",
		"array_struct",
		(f"{DECODE}::counted::COUNTED", f"{ENCODE}::counted::COUNTED"),
	),
	Feature("`flatten` in `#[cbor(array)]` (descriptors only)", "spliced", "array_struct", ()),
	Feature(
		"`flatten` of an `Option` of a keyed enum",
		"flatten_choice",
		"flatten_choice_reference",
		(f"{DECODE}::chosen::CHOSEN", f"{DECODE}::chosen::MAP_INT_CHOICE"),
	),
	Feature(
		"`flatten` of a keyed enum in 8 parents, one per other map ops form (the cost is all 8's)",
		"flatten_choice_forms",
		"flatten_choice_forms_reference",
		tuple(
			f"{DECODE}::chosen::MAP_{keys}{unknown}CHOICE"
			for keys, unknown in (
				("", ""),
				("", "DENY_"),
				("", "OTHER_"),
				("INT_", "DENY_"),
				("INT_", "OTHER_"),
				("MIXED_", ""),
				("MIXED_", "DENY_"),
				("MIXED_", "OTHER_"),
			)
		),
	),
	Feature(
		"`#[cbor(sequence)]`",
		"sequence",
		"array_struct",
		(f"{DECODE}::sequence::SEQUENCE", f"{ENCODE}::sequence::SEQUENCE"),
		decoding=ROUNDTRIP_SEQUENCE,
	),
	Feature(
		"`skip_serializing_if` in `#[cbor(sequence)]` (next item's head)",
		"sequence_headed",
		"sequence",
		(f"{DECODE}::sequence::SEQUENCE_HEADED_NARROW", f"{ENCODE}::sequence::SEQUENCE_HEADED"),
		decoding=ROUNDTRIP_SEQUENCE,
	),
	Feature(
		"flattened heapless `Vec` of `array` groups in `#[cbor(sequence)]`",
		"flattened_tail",
		"sequence_headed",
		(
			f"{DECODE}::spliced::SPLICED",
			f"{ENCODE}::spliced::SPLICED",
			f"{DECODE}::sequence::SEQUENCE_HEADED",
		),
		decoding=ROUNDTRIP_SEQUENCE,
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"flattened alloc `Vec` of `array` groups in `#[cbor(sequence)]`",
		"flattened_tail_alloc",
		"sequence_headed",
		(f"{DECODE}::heap::SPLICED", f"{ENCODE}::spliced::SPLICED"),
		decoding=ROUNDTRIP_SEQUENCE,
		cargo_features=(ALLOC,),
	),
	Feature("tuple", "tuple", "struct", (f"{DECODE}::array::TUPLE", f"{ENCODE}::array::ARRAY")),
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
	Feature("`Nullable<nested>`", "nullable", "option_nested", (f"{DECODE}::nullable::NULLABLE",)),
	Feature("integer index", "index", "enum", (f"{DECODE}::index::INDEX", f"{ENCODE}::index::INDEX")),
	Feature(
		"positional index variants",
		"index_positional",
		"index_positional_reference",
		(
			f"{DECODE}::index::INDEX_POSITIONAL",
			f"{ENCODE}::index::INDEX_POSITIONAL",
			f"{ENCODE}::index::INDEXED",
			f"{ENCODE}::index::INDEXED_COUNTED",
		),
	),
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
		"untagged tag sets",
		"untagged_tag_sets",
		"untagged_tag_set",
		(f"{DECODE}::untagged::UNTAGGED_TAGS",),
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
			f"{BOUND}::dec_within::<true, 0, {BOUND}::AtMost<4>>",
			f"{BOUND}::dec_within::<false, 0, {BOUND}::AtMost<4>>",
		),
	),
	Feature(
		"`min_len`",
		"min_len",
		"strings",
		(
			f"{ENCODE}::limited::ADMITTED",
			f"{LEAST}::at_least::<",
			f"{BOUND}::dec_within::<true, 2, {BOUND}::Unbounded>",
			f"{BOUND}::dec_within::<false, 1, {BOUND}::Unbounded>",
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
		"`other`, counted (`Skipped`), under `max_len`",
		"other_skipped_max_len",
		"other_skipped",
		(f"{OTHER_WITHIN}::count_within::<2>",),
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
			"cbor_static::engine::raw::equal::same",
			"cbor_static::engine::raw::other::distinct_from",
		),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"`other`, captured (`Vec<RawEntry>`), under `max_len`",
		"other_entries_max_len",
		"other_entries",
		(
			f"{ENCODE}::entries_within::open_within::<2>",
			f"{OTHER_WITHIN}::captured::capture_within::<4, usize, 2>",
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
		"`TooDeep` ending a recursive type's nesting",
		"too_deep",
		"too_deep_reference",
		tuple(f"{LEAF}::{kind}_scalar::<cbor_static::too_deep::TooDeep>" for kind in ("enc", "dec")),
		cargo_features=(HEAPLESS,),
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
		(f"{DECODE}::owned::value::<true, {BOUND}::Unbounded>", f"{STRINGS}::bounded::enc_string::<8, u8>"),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"heapless `Vec<u8>` under `#[cbor(bytes)]`",
		"heapless_bytes",
		"struct",
		(
			f"{DECODE}::owned::value::<false, {BOUND}::Unbounded>",
			f"{STRINGS}::bounded::append_vec::<8, u8, {BOUND}::Unbounded>",
		),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"`Tagged` over any value",
		"tagged",
		"struct",
		(f"{ENCODE}::tag::TAG", f"{LEAF}::dec_tagged::<1, u32>"),
	),
	Feature(
		"`AnyTag`",
		"any_tag",
		"struct",
		(f"{ENCODE}::any_tag::open::<", f"{DECODE}::any_tag::dec_any_tag::<"),
	),
	Feature(
		"`by_keys`: two map variants told apart by their keys",
		"by_keys",
		"by_keys_reference",
		(f"{DECODE}::by_keys::UNTAGGED_KEYS", f"{ENCODE}::by_keys::open::<"),
	),
	Feature(
		"`by_keys` beside variants whose tag numbers tell them apart",
		"by_keys_tags",
		"by_keys_tags_reference",
		(f"{DECODE}::by_keys::UNTAGGED_KEYS_TAGS", f"{ENCODE}::by_keys::open::<"),
	),
	Feature(
		"`AnyTag` after untagged variants that claim tag numbers",
		"untagged_claimed",
		"untagged_claimed_reference",
		(f"{ENCODE}::claimed::UNTAGGED_CLAIMED", f"{ENCODE}::claimed::UNTAGGED_CLAIMED_NARROW"),
	),
	Feature(
		"`AnyTag` after head-decided fields that claim tag numbers",
		"sequence_claimed",
		"sequence_claimed_reference",
		(
			f"{ENCODE}::claimed::SEQUENCE_HEADED_CLAIMED",
			f"{ENCODE}::claimed::SEQUENCE_HEADED_CLAIMED_NARROW",
		),
		decoding=ROUNDTRIP_SEQUENCE,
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
			f"{ENCODE}::embedded::counted_open::<u32, true>",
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
			f"{ENCODE}::embedded::counted_open::<u32, false>",
			f"{ENCODE}::embedded::next",
			"cbor_static::engine::raw::embedded::store_wrapped::<u32>",
		),
	),
	Feature(
		"`Wrapped<Option<T>>`",
		"wrapped_option",
		"wrapped",
		(
			f"{ENCODE}::wrapped_option::open::<u32>",
			"cbor_static::engine::raw::wrapped_option::store::<u32>",
		),
	),
	Feature(
		"`Verbatim<T>`",
		"verbatim",
		"struct",
		(f"{DECODE}::raw::RAW", "cbor_static::engine::raw::verbatim::store::<u32>"),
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
		(f"{DECODE}::seq::entry_within::<false, 0, {BOUND}::Unbounded>", f"{ENCODE}::seq::SEQ"),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"heapless `LinearMap`",
		"heapless_map",
		"struct",
		(
			f"{DECODE}::linear_map::entry_within::<false, 0, {BOUND}::Unbounded>",
			f"{ENCODE}::linear_map::LINEAR_MAP",
		),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"`min_len` beside `max_len` on heapless `Vec` and `LinearMap`",
		"heapless_min_len",
		"heapless_max_len",
		(
			f"{ENCODE}::limited::ADMITTED",
			f"{LEAST}::at_least::<",
			f"{DECODE}::seq::entry_within::<false, 1, {BOUND}::AtMost<4>>",
			f"{DECODE}::linear_map::entry_within::<false, 1, {BOUND}::AtMost<4>>",
		),
		cargo_features=(HEAPLESS,),
	),
	Feature(
		"alloc `Vec`",
		"alloc_vec",
		"struct",
		(
			f"{DECODE}::seq::entry_within::<true, 0, {BOUND}::Unbounded>",
			f"{ENCODE}::seq::SEQ",
			f"{HEAP}::at::<u32, {GLOBAL}, {BOUND}::Unbounded>",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"alloc `String`",
		"alloc_string",
		"struct",
		(
			f"{DECODE}::heap::held::<true, {BOUND}::Unbounded>",
			f"{STRINGS}::enc_text::<alloc::string::String>",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"alloc `Vec<u8>` under `#[cbor(bytes)]`",
		"alloc_bytes",
		"struct",
		(
			f"{DECODE}::heap::held::<false, {BOUND}::Unbounded>",
			f"{STRINGS}::enc_view::<alloc::vec::Vec<u8>>",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`Box`",
		"alloc_box",
		"struct",
		(
			f"{DECODE}::heap::BOXED",
			*(f"{HEAP}::{name}::<u32, {GLOBAL}>" for name in ("allocate", "release", "unboxed")),
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`Bounded`",
		"alloc_bounded",
		"struct",
		(
			f"{ENCODE}::limited::LIMITED",
			f"{DECODE}::heap::held::<true, {BOUND}::AtMost<8>>",
			f"{HEAP}::append_text::<{BOUND}::AtMost<8>>",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`max_len` on alloc `Vec` and bytes",
		"alloc_max_len",
		"struct",
		(
			f"{DECODE}::seq::entry_within::<true, 0, {BOUND}::AtMost<4>>",
			f"{DECODE}::heap::held::<false, {BOUND}::AtMost<4>>",
			f"{HEAP}::at::<u32, {GLOBAL}, {BOUND}::AtMost<4>>",
			f"{HEAP}::append_bytes::<{GLOBAL}, {BOUND}::AtMost<4>>",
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
			f"cbor_static::engine::raw::other::allocated::capture::<{GLOBAL}>",
			"cbor_static::engine::raw::other::distinct",
			"cbor_static::engine::raw::equal::same",
			"cbor_static::engine::raw::other::distinct_from",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`other`, captured (alloc `Vec<RawEntry>`), under `max_len`",
		"alloc_other_entries_max_len",
		"alloc_other_entries",
		(
			f"{ENCODE}::entries_within::open_within::<2>",
			f"{OTHER_WITHIN}::allocated::capture_within::<{GLOBAL}, 2>",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"alloc `BTreeMap`",
		"btree_map",
		"struct",
		(
			f"{DECODE}::linear_map::entry_within::<true, 0, {BOUND}::Unbounded>",
			f"{ENCODE}::btree::BTREE_MAP",
			*(f"{HEAP}::{name}::<u8, u32>" for name in ("settle", "after", "entry", "len_of", "assemble")),
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"alloc `BTreeMap`, decode-only",
		"btree_map_decode",
		"struct_decode",
		(f"{DECODE}::linear_map::entry_within::<true, 0, {BOUND}::Unbounded>",),
		DECODE_ONLY,
		(ALLOC,),
	),
	Feature(
		"`max_len` on alloc `BTreeMap`",
		"btree_max_len",
		"struct",
		(
			f"{DECODE}::linear_map::entry_within::<true, 0, {BOUND}::AtMost<4>>",
			f"{HEAP}::at::<(u8, u32), {GLOBAL}, {BOUND}::AtMost<4>>",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`min_len` on alloc `Vec` and `String`",
		"alloc_min_len",
		"alloc_containers",
		(
			f"{ENCODE}::limited::ADMITTED",
			f"{LEAST}::at_least::<",
			f"{LEAST}::finish_at_least::<1>",
			f"{DECODE}::seq::entry_within::<true, 1, {BOUND}::Unbounded>",
		),
		cargo_features=(ALLOC,),
	),
	Feature(
		"`min_len` on alloc `BTreeMap`",
		"btree_min_len",
		"btree_map",
		(f"{LEAST}::at_least::<", f"{DECODE}::linear_map::entry_within::<true, 1, {BOUND}::Unbounded>"),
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
		"`embedded-io` `from_buf_reader`",
		"embedded_io_buffered",
		"struct",
		("cbor_static::streams::consumed::<!>",),
		"roundtrip_embedded_io_buffered",
		(EMBEDDED_IO,),
	),
	Feature(
		"`to_slice_indefinite`",
		"indefinite",
		"struct",
		("<cbor_static::engine::indefinite::Transcoder>::resume",),
		"roundtrip_indefinite",
	),
	Feature(
		"heapless `LinearMap`, decode-only",
		"heapless_map_decode",
		"struct_decode",
		(f"{DECODE}::linear_map::entry_within::<false, 0, {BOUND}::Unbounded>",),
		DECODE_ONLY,
		(HEAPLESS,),
	),
)
REFERENCE_DECODINGS: Final = {"struct_decode": DECODE_ONLY, "sequence_claimed_reference": ROUNDTRIP_SEQUENCE}
BY_TEMPLATE: Final = {feature.template: feature for feature in FEATURES}
BY_CARGO_SET: Final = {
	name: tuple(feature for feature in FEATURES if cargo_set(feature.cargo_features) == name)
	for name in dict.fromkeys(cargo_set(feature.cargo_features) for feature in FEATURES)
}
