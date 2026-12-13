"""Informational: flash by key form at small N, each form's ratio to postcard, and what the forms link."""

import sys
from typing import TYPE_CHECKING, Final

from harness import markdown
from harness.backends import BACKENDS
from harness.backends.cbor_static import FORMS
from harness.backends.serde import POSTCARD
from harness.gate import PROFILE_LABELS, breakdown, built_by, by_count, load
from harness.markdown import Align, Column
from harness.measure import GATE_TARGET, HARNESS, PROFILES
from harness.model import SHAPES

if TYPE_CHECKING:
	from harness.measure import Measurement

SMALL_COUNTS: Final = (1, 2, 4)


def main() -> int:
	rows = load()
	text = "\n\n".join(
		(
			f"## Key forms (informational), flash in bytes, {GATE_TARGET}",
			f"Built by: {' AND '.join(sorted(built_by(rows, tuple(BACKENDS))))}",
			(
				"Keyed forms omit a `None`. cbor-static's array form writes null for one and leaves "
				"trailing ones off; postcard writes a tag byte. cbor-static's array form writes its enums' "
				"struct variant as a positional variant. The integer-key enums each have their own discriminants and "
				"keys, so none folds into another; the array form's are alike. The `-slice` backends round-trip through "
				"`from_slice`/`to_slice`, the others through the streaming `Decoder`/`Encoder`; the `-deny-` backend's structs refuse "
				"unknown fields; the `-engine-slice` backend's are `streaming`, so it is the engine through the "
				"same slice calls, the direct path's baseline. The `-lean` backends are the same built with the "
				"feature lean-errors, whose errors name no field and leave a break to whatever reads the item. "
				"The rich minicbor-derive rows use "
				"minicbor-derive's own enum encoding, which differs from cbor-static's `index`."
			),
			f"### Small N: flash at N={', '.join(map(str, SMALL_COUNTS))}",
			small_n(rows),
			f"### Target: flat, each cbor-static form against {POSTCARD.name} (flash / postcard, and the excess over postcard)",
			against_postcard(rows),
			"### Fixed cost by form: largest symbols at N=1, flat, opt-level z",
			breakdown(FORMS),
		)
	)
	(HARNESS / "forms.md").write_text(text + "\n")
	print(text)
	return 0


def small_n(rows: list[Measurement]) -> str:
	return markdown.table(
		(
			Column("shape"),
			Column("opt"),
			Column("form"),
			Column("backend"),
			*(Column(f"N={n}", Align.NUMBER) for n in SMALL_COUNTS),
		),
		(
			(
				shape,
				PROFILE_LABELS[profile],
				backend.form.name.lower(),
				backend.name,
				*(flash_or_missing(flashes.get(n)) for n in SMALL_COUNTS),
			)
			for shape in SHAPES
			for profile in PROFILES
			for backend in sorted(BACKENDS.values(), key=lambda b: b.form.value)
			for flashes in (by_count(rows, lambda m: m.flash, backend.name, shape, profile),)
		),
	)


def against_postcard(rows: list[Measurement]) -> str:
	return markdown.table(
		(Column("opt"), Column("backend"), *(Column(f"N={n}", Align.NUMBER) for n in SMALL_COUNTS)),
		(
			(
				PROFILE_LABELS[profile],
				backend.name,
				*(ratio(flashes.get(n), postcard.get(n)) for n in SMALL_COUNTS),
			)
			for profile in PROFILES
			for postcard in (by_count(rows, lambda m: m.flash, POSTCARD.name, "flat", profile),)
			for backend in FORMS
			for flashes in (by_count(rows, lambda m: m.flash, backend.name, "flat", profile),)
		),
	)


def flash_or_missing(flash: int | None) -> str:
	"""
	>>> flash_or_missing(4446), flash_or_missing(None)
	('4,446', 'missing')
	"""
	return "missing" if flash is None else f"{flash:,}"


def ratio(flash: int | None, postcard: int | None) -> str:
	"""
	>>> ratio(1682, 1446)
	'1,682 / 1,446 (+16%)'
	>>> ratio(None, 1446), ratio(1682, None)
	('missing', 'missing')
	"""
	return (
		f"{flash:,} / {postcard:,} ({flash / postcard - 1:+.0%})"
		if flash is not None and postcard is not None
		else "missing"
	)


if __name__ == "__main__":
	sys.exit(main())
