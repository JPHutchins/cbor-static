"""The direct path's flash at every swept count, held exactly to the checked-in record."""

import json
import sys
import tomllib
from itertools import groupby
from typing import TYPE_CHECKING, Annotated, Final, NamedTuple

from cyclopts import App
from pydantic import BaseModel, ConfigDict, Field, StringConstraints

from harness import markdown
from harness.backends.backend import ROOT
from harness.backends.cbor_static import SLICE_FORMS
from harness.fit import fits
from harness.forms import flash_or_missing
from harness.gate import PROFILE_LABELS, by_count, find, load
from harness.markdown import Align, Column
from harness.measure import COUNTS, GATE_TARGET, PROFILES
from harness.model import SHAPES

if TYPE_CHECKING:
	from collections.abc import Iterable, Mapping

	from harness.fit import Fit
	from harness.measure import Measurement

RECORD: Final = ROOT / "harness" / "direct-sizes.toml"
GATED: Final = tuple(form.name for form in SLICE_FORMS)
RECORDING: Final = "Record a change with `camas harness.direct_sizes_fix`; a growth needs JP's OK, given in the commit that records it."


class Point(NamedTuple):
	"""One gated number: a direct-path form's flash for a shape, a profile and a message count."""

	backend: str
	shape: str
	profile: str
	message_count: int

	def __str__(self) -> str:
		"""
		>>> str(Point("cbor-static-array-slice", "flat", "release-s", 4))
		'cbor-static-array-slice flat s N=4'
		"""
		return f"{self.backend} {self.shape} {PROFILE_LABELS[self.profile]} N={self.message_count}"


class Record(NamedTuple):
	rustc: str
	flash: Mapping[Point, int]


type Count = Annotated[str, StringConstraints(pattern=r"^n[1-9][0-9]*$")]


class RecordFile(BaseModel):
	"""The record as TOML holds it: beside the compiler, each form's flash by shape, profile and count."""

	model_config = ConfigDict(extra="allow", frozen=True, strict=True)
	__pydantic_extra__: dict[str, dict[str, dict[str, dict[Count, int]]]] = Field(init=False)
	rustc: str


app = App(help=__doc__)


@app.default
def unnamed() -> int:
	app.help_print()
	return 2


@app.command
def fix() -> int:
	RECORD.write_text(render(measured(load())))
	return 0


@app.command
def check() -> int:
	rows = load()
	changes = drift(parse(RECORD.read_text()), measured(rows))
	print(
		"\n\n".join(
			(
				f"## Direct-path sizes: {'FAIL' if changes else 'PASS'}",
				f"Flash in bytes, {GATE_TARGET}, held exactly to {RECORD.name}",
				table(rows),
				"\n".join((*changes, RECORDING)) if changes else f"{RECORD.name}: unchanged",
			)
		)
	)
	return int(bool(changes))


def measured(rows: Iterable[Measurement]) -> Record:
	"""The gated forms' rows on the gate target, which one compiler must have built.

	>>> from harness.measure import Measurement
	>>> row = Measurement(GATED[0], "flat", GATE_TARGET, "release", 1, 1868, 0, "rustc 1")
	>>> measured([row, row._replace(backend="postcard")])
	Record(rustc='rustc 1', flash={Point(backend='cbor-static-intkeys-slice', shape='flat', profile='release', message_count=1): 1868})
	>>> measured([row, row._replace(message_count=2, rustc="rustc 2")])
	Traceback (most recent call last):
	ValueError: the direct-path rows need one compiler, not ['rustc 1', 'rustc 2']

	Raises:
		ValueError: If no compiler, or more than one, built the gated rows.
	"""
	gated = [m for m in rows if m.target == GATE_TARGET and m.backend in GATED]
	match sorted({m.rustc for m in gated}):
		case [rustc]:
			return Record(
				rustc, {Point(m.backend, m.shape, m.profile, m.message_count): m.flash for m in gated}
			)
		case compilers:
			raise ValueError(f"the direct-path rows need one compiler, not {compilers}")


def render(record: Record) -> str:
	"""The compiler, then a table per form, shape and profile, its counts in order.

	>>> sample = Record("rustc 1", {Point("f", "flat", "release", 2): 20, Point("f", "flat", "release", 1): 10})
	>>> print(render(sample), end="")
	rustc = "rustc 1"
	<BLANKLINE>
	[f.flat.release]
	n1 = 10
	n2 = 20
	>>> parse(render(sample)) == sample
	True
	"""
	return f"rustc = {json.dumps(record.rustc)}\n" + "".join(
		f"\n[{backend}.{shape}.{profile}]\n"
		+ "".join(f"n{point.message_count} = {flash}\n" for point, flash in points)
		for (backend, shape, profile), points in groupby(
			sorted(record.flash.items()), key=lambda item: item[0][:3]
		)
	)


def parse(text: str) -> Record:
	r"""
	>>> parse('rustc = "r"\n[f.flat.release]\nn1 = "10"')
	Traceback (most recent call last):
	pydantic_core._pydantic_core.ValidationError: 1 validation error for RecordFile
	f.flat.release.n1
	  Input should be a valid integer [type=int_type, input_value='10', input_type=str]
	...
	>>> parse('rustc = "r"\n[f.flat.release]\none = 10')
	Traceback (most recent call last):
	pydantic_core._pydantic_core.ValidationError: 1 validation error for RecordFile
	f.flat.release.one.[key]
	  String should match pattern '^n[1-9][0-9]*$' [type=string_pattern_mismatch, input_value='one', input_type=str]
	...
	"""
	file = RecordFile.model_validate(tomllib.loads(text))
	return Record(
		file.rustc,
		{
			Point(backend, shape, profile, int(count.removeprefix("n"))): flash
			for backend, shapes in file.__pydantic_extra__.items()
			for shape, profiles in shapes.items()
			for profile, counts in profiles.items()
			for count, flash in counts.items()
		},
	)


def drift(recorded: Record, measurement: Record) -> tuple[str, ...]:
	"""Every way the measurement differs from the record.

	>>> point = Point("f", "flat", "release", 1)
	>>> drift(Record("rustc 1", {point: 10}), Record("rustc 1", {point: 11}))
	('f flat z N=1: 10 -> 11 B (+1): grew',)
	>>> drift(Record("rustc 1", {point: 10}), Record("rustc 2", {}))
	('built by rustc 2, recorded for rustc 1', 'f flat z N=1: 10 B -> not measured')
	>>> drift(Record("rustc 1", {point: 10}), Record("rustc 1", {point: 10}))
	()
	"""
	return (
		*(
			(f"built by {measurement.rustc}, recorded for {recorded.rustc}",)
			if measurement.rustc != recorded.rustc
			else ()
		),
		*(
			change(point, recorded.flash.get(point), measurement.flash.get(point))
			for point in sorted(recorded.flash.keys() | measurement.flash.keys())
			if recorded.flash.get(point) != measurement.flash.get(point)
		),
	)


def change(point: Point, old: int | None, new: int | None) -> str:
	"""
	>>> point = Point("f", "rich", "release-s", 32)
	>>> change(point, 2000, 1990), change(point, None, 10)
	('f rich s N=32: 2,000 -> 1,990 B (-10): shrank', 'f rich s N=32: not recorded -> 10 B')
	>>> change(point, None, None)
	Traceback (most recent call last):
	ValueError: f rich s N=32: in neither the record nor the measurement

	Raises:
		ValueError: If the point is on neither side.
	"""
	match old, new:
		case int(), int():
			return f"{point}: {old:,} -> {new:,} B ({new - old:+,}): {'grew' if new > old else 'shrank'}"
		case int(), None:
			return f"{point}: {old:,} B -> not measured"
		case None, int():
			return f"{point}: not recorded -> {new:,} B"
		case _:
			raise ValueError(f"{point}: in neither the record nor the measurement")


def table(rows: list[Measurement]) -> str:
	r"""
	>>> from harness.measure import Measurement
	>>> measured = [Measurement(GATED[0], "flat", GATE_TARGET, "release", n, f, 0, "r") for n, f in ((1, 1682), (2, 1964), (4, 2528))]
	>>> print(*table(measured).splitlines()[:4], sep="\n")
	| form | shape | opt | N=1 | N=2 | N=4 | N=8 | N=16 | N=32 | fixed + per type (fit, not gated) |
	|---|---|---|---:|---:|---:|---:|---:|---:|---|
	| cbor-static-intkeys-slice | flat | z | 1,682 | 1,964 | 2,528 | missing | missing | missing | 1,400 + 282 |
	| cbor-static-intkeys-slice | flat | s | missing | missing | missing | missing | missing | missing | missing |
	"""
	found = fits([m for m in rows if m.backend in GATED], lambda m: m.flash)
	return markdown.table(
		(
			Column("form"),
			Column("shape"),
			Column("opt"),
			*(Column(f"N={n}", Align.NUMBER) for n in COUNTS),
			Column("fixed + per type (fit, not gated)"),
		),
		(
			(
				backend,
				shape,
				PROFILE_LABELS[profile],
				*(flash_or_missing(flashes.get(n)) for n in COUNTS),
				fitted(find(found, backend, shape, profile)),
			)
			for backend in GATED
			for shape in SHAPES
			for profile in PROFILES
			for flashes in (by_count(rows, lambda m: m.flash, backend, shape, profile),)
		),
	)


def fitted(found: Fit | None) -> str:
	"""
	>>> from harness.fit import Fit
	>>> fitted(Fit("f", "flat", "t", "release", 2112.4, 281.6, 10898)), fitted(None)
	('2,112 + 282', 'missing')
	"""
	return "missing" if found is None else f"{found.intercept:,.0f} + {found.per_type:,.0f}"


if __name__ == "__main__":
	sys.exit(app())
