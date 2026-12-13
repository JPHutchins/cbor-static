"""Code, comment, doctest, test and Kani lines of the workspace's Rust crates and Python harness."""

from enum import StrEnum
from typing import TYPE_CHECKING, NamedTuple, Never

if TYPE_CHECKING:
	from collections.abc import Mapping


class Kind(StrEnum):
	CODE = "code"
	COMMENT = "comment"


class Region(StrEnum):
	"""What compiles a line: every build, only tests, or only Kani."""

	SOURCE = "source"
	TEST = "test"
	KANI = "kani"


class Line(NamedTuple):
	kind: Kind
	region: Region
	doctest: bool


class Rows(NamedTuple):
	"""The rows a parser found to hold code, comments, and doctests."""

	code: frozenset[int]
	comment: frozenset[int]
	doctest: frozenset[int]


def classified(source: str, found: Rows, regions: Mapping[int, Region], region: Region) -> tuple[Line, ...]:
	r"""Each non-blank row of `source`, from what a parser `found` and the rows a narrower region than
	`region` compiles.

	>>> for line in classified("a\n\n  // b\nc", Rows(frozenset({0, 3}), frozenset({2}), frozenset({2})), {3: Region.TEST}, Region.SOURCE):
	...     print(*line)
	code source False
	comment source True
	code test False
	>>> classified("a", Rows(frozenset(), frozenset(), frozenset()), {}, Region.SOURCE)
	Traceback (most recent call last):
	...
	ValueError: line 1 holds neither code nor a comment
	"""
	return tuple(
		Line(
			Kind.CODE if row in found.code else Kind.COMMENT if row in found.comment else unclassified(row),
			regions.get(row, region),
			row in found.doctest,
		)
		for row, text in enumerate(source.split("\n"))
		if text.strip()
	)


def unclassified(row: int) -> Never:
	"""
	Raises:
		ValueError: a non-blank line holds no token.
	"""
	raise ValueError(f"line {row + 1} holds neither code nor a comment")
