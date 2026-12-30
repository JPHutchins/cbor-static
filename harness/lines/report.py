"""The lines of each area of the workspace, per file and region, and their markdown tables."""

import operator
from enum import StrEnum
from itertools import accumulate, groupby
from typing import TYPE_CHECKING, Final, NamedTuple

from pydantic import BaseModel, ConfigDict

from harness import markdown
from harness.lines import Kind, Line, Region, python, rust
from harness.markdown import Align, Column

if TYPE_CHECKING:
	from collections.abc import Callable, Iterable, Iterator

lazy from pathlib import Path


class Language(StrEnum):
	RUST = "rust"
	PYTHON = "python"


class Area(NamedTuple):
	"""Files counted together, in `region` unless their crate's `cfg` or a `test_` name narrows it. A
	file belongs to the first area whose patterns match it.
	"""

	name: str
	language: Language
	patterns: tuple[str, ...]
	crate: str | None = None
	targeted: bool = False
	region: Region = Region.SOURCE


AREAS: Final = (
	Area("cbor-static", Language.RUST, ("cbor-static/src/**/*.rs",), "cbor-static/src/lib.rs", targeted=True),
	Area(
		"cbor-static-codegen",
		Language.RUST,
		("cbor-static-codegen/src/**/*.rs",),
		"cbor-static-codegen/src/lib.rs",
		targeted=True,
	),
	Area(
		"cbor-static-derive",
		Language.RUST,
		("cbor-static-derive/src/**/*.rs",),
		"cbor-static-derive/src/lib.rs",
		targeted=True,
	),
	Area("cbor-static/tests", Language.RUST, ("cbor-static/tests/**/*.rs",), region=Region.TEST),
	Area(
		"cbor-static-codegen/tests",
		Language.RUST,
		("cbor-static-codegen/tests/**/*.rs",),
		region=Region.TEST,
	),
	Area(
		"cbor-static-conformance/src",
		Language.RUST,
		("cbor-static-conformance/src/**/*.rs",),
		"cbor-static-conformance/src/lib.rs",
	),
	Area(
		"cbor-static-conformance/tests",
		Language.RUST,
		("cbor-static-conformance/tests/**/*.rs",),
		region=Region.TEST,
	),
	Area("cbor-static-conformance/examples", Language.RUST, ("cbor-static-conformance/examples/**/*.rs",)),
	Area("fuzz/src", Language.RUST, ("fuzz/src/**/*.rs",), "fuzz/src/lib.rs"),
	Area("fuzz/fuzz_targets", Language.RUST, ("fuzz/fuzz_targets/**/*.rs",)),
	Area("tasks.py", Language.PYTHON, ("tasks.py", "*/tasks.py", "*/*/tasks.py")),
	Area("nix/smp_vectors", Language.PYTHON, ("nix/smp_vectors/*.py",)),
	Area("harness", Language.PYTHON, ("harness/**/*.py",)),
)
TEMPLATES: Final = "harness/templates/**/*.rs"


class Counted(BaseModel):
	"""One file's lines in one region."""

	model_config = ConfigDict(extra="forbid", frozen=True)
	path: str
	area: str
	module: str
	region: Region
	code: int
	comment: int
	doctest: int


class Measure(NamedTuple):
	"""A column of the tables: one kind of line, counted in one region."""

	region: Region
	name: str
	count: Callable[[Counted], int]

	@property
	def header(self) -> str:
		"""
		>>> [measure.header for measure in MEASURES]
		['code', 'comment', 'doctest', 'test code', 'test comment', 'kani code', 'kani comment']
		"""
		return self.name if self.region is Region.SOURCE else f"{self.region} {self.name}"


MEASURES: Final = (
	Measure(Region.SOURCE, "code", lambda each: each.code),
	Measure(Region.SOURCE, "comment", lambda each: each.comment),
	Measure(Region.SOURCE, "doctest", lambda each: each.doctest),
	Measure(Region.TEST, "code", lambda each: each.code),
	Measure(Region.TEST, "comment", lambda each: each.comment),
	Measure(Region.KANI, "code", lambda each: each.code),
	Measure(Region.KANI, "comment", lambda each: each.comment),
)


def totals(counted: tuple[Counted, ...]) -> tuple[int, ...]:
	"""The files `counted` holds, then each measure summed over them.

	>>> source = Counted(path="a", area="x", module="a", region=Region.SOURCE, code=3, comment=2, doctest=1)
	>>> totals((source, source.model_copy(update={"region": Region.KANI, "doctest": 0})))
	(1, 3, 2, 1, 0, 0, 3, 2)
	"""
	return (
		len({each.path for each in counted}),
		*(
			sum(measure.count(each) for each in counted if each.region is measure.region)
			for measure in MEASURES
		),
	)


def counted(root: Path) -> tuple[Counted, ...]:
	"""Every file of every area under `root`, one record per region that holds its lines."""
	return tuple(
		record
		for area, files in claimed(root)
		for file, region in files
		for record in records(root, area, file, lines(area, file, region))
	)


def left_out(root: Path) -> str:
	"""
	>>> import tempfile
	>>> from pathlib import Path
	>>> with tempfile.TemporaryDirectory() as tmp:
	...     (Path(tmp) / "harness" / "templates" / "a").mkdir(parents=True)
	...     _ = (Path(tmp) / "harness" / "templates" / "a" / "b.rs").write_text("$body")
	...     left_out(Path(tmp))
	'Left out: 1 Rust templates, `harness/templates/**/*.rs`, most of which are no Rust until rendered'
	"""
	return f"Left out: {len(tuple(root.glob(TEMPLATES))):,} Rust templates, `{TEMPLATES}`, most of which are no Rust until rendered"


def claimed(root: Path) -> Iterator[tuple[Area, tuple[tuple[Path, Region], ...]]]:
	"""Each area's files, less those an earlier area matched, and the region each is in."""
	matched = tuple(
		frozenset(file for pattern in area.patterns for file in root.glob(pattern)) for area in AREAS
	)
	return (
		(area, tuple((file, regions.get(file, default(area, file))) for file in sorted(files - earlier)))
		for area, files, earlier, regions in zip(
			AREAS,
			matched,
			accumulate(matched, operator.or_, initial=frozenset[Path]()),
			(rust.crate(root / area.crate) if area.crate else {} for area in AREAS),
			strict=False,
		)
	)


def default(area: Area, file: Path) -> Region:
	"""
	>>> from pathlib import Path
	>>> default(AREAS[-1], Path("harness/test_gate.py")), default(AREAS[-1], Path("harness/gate.py"))
	(<Region.TEST: 'test'>, <Region.SOURCE: 'source'>)
	>>> default(AREAS[3], Path("cbor-static/tests/io.rs"))
	<Region.TEST: 'test'>
	"""
	return Region.TEST if area.language is Language.PYTHON and file.name.startswith("test_") else area.region


def lines(area: Area, file: Path, region: Region) -> tuple[Line, ...]:
	match area.language:
		case Language.RUST:
			return rust.lines(file.read_bytes(), region)
		case Language.PYTHON:
			return python.lines(file.read_text(), region)


def records(root: Path, area: Area, file: Path, found: tuple[Line, ...]) -> Iterator[Counted]:
	return (
		Counted(
			path=file.relative_to(root).as_posix(),
			area=area.name,
			module=module(root, area, file),
			region=region,
			code=sum(line.kind is Kind.CODE for line in group),
			comment=sum(line.kind is Kind.COMMENT for line in group),
			doctest=sum(line.doctest for line in group),
		)
		for region, group in (
			(region, tuple(group))
			for region, group in groupby(
				sorted(found, key=lambda line: line.region), key=lambda line: line.region
			)
		)
	)


def module(root: Path, area: Area, file: Path) -> str:
	"""The first path segment under a targeted crate's `src`: a directory or a file.

	>>> from pathlib import Path
	>>> module(Path("/r"), AREAS[0], Path("/r/cbor-static/src/engine/decode/map.rs")), module(Path("/r"), AREAS[0], Path("/r/cbor-static/src/lib.rs"))
	('engine', 'lib.rs')
	>>> module(Path("/r"), AREAS[3], Path("/r/cbor-static/tests/io.rs"))
	''
	"""
	return file.relative_to((root / area.crate).parent).parts[0] if area.targeted and area.crate else ""


COLUMNS: Final = tuple(
	Column(header, Align.NUMBER) for header in ("files", *(measure.header for measure in MEASURES))
)


def tables(found: tuple[Counted, ...]) -> str:
	"""The targeted crates per module, then every other area.

	>>> one = Counted(path="cbor-static/src/a.rs", area="cbor-static", module="a.rs", region=Region.SOURCE, code=1200, comment=3, doctest=2)
	>>> print(tables((one, one.model_copy(update={"path": "fuzz/src/lib.rs", "area": "fuzz/src", "module": ""}))))
	### Targeted: each crate's source, per module
	<BLANKLINE>
	| crate | module | files | code | comment | doctest | test code | test comment | kani code | kani comment |
	|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
	| cbor-static | a.rs | 1 | 1,200 | 3 | 2 | 0 | 0 | 0 | 0 |
	| cbor-static | all | 1 | 1,200 | 3 | 2 | 0 | 0 | 0 | 0 |
	<BLANKLINE>
	### Reported, not targeted
	<BLANKLINE>
	| area | files | code | comment | doctest | test code | test comment | kani code | kani comment |
	|---|---:|---:|---:|---:|---:|---:|---:|---:|
	| fuzz/src | 1 | 1,200 | 3 | 2 | 0 | 0 | 0 | 0 |
	"""
	return "\n".join(
		(
			"### Targeted: each crate's source, per module",
			"",
			markdown.table(
				(Column("crate"), Column("module"), *COLUMNS),
				(
					row
					for area in AREAS
					if area.targeted
					for row in (
						*(
							(area.name, name, *cells(totals(group)))
							for name, group in grouped(each for each in found if each.area == area.name)
						),
						(
							area.name,
							"all",
							*cells(totals(tuple(each for each in found if each.area == area.name))),
						),
					)
					if any(each.area == area.name for each in found)
				),
			),
			"",
			"### Reported, not targeted",
			"",
			markdown.table(
				(Column("area"), *COLUMNS),
				(
					(area.name, *cells(totals(tuple(each for each in found if each.area == area.name))))
					for area in AREAS
					if not area.targeted and any(each.area == area.name for each in found)
				),
			),
		)
	)


def grouped(found: Iterable[Counted]) -> Iterator[tuple[str, tuple[Counted, ...]]]:
	return (
		(name, tuple(group))
		for name, group in groupby(sorted(found, key=lambda each: each.module), key=lambda each: each.module)
	)


def cells(found: tuple[int, ...]) -> tuple[str, ...]:
	return tuple(f"{value:,}" for value in found)
