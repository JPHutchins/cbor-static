"""The markdown tables every report writes."""

from enum import StrEnum
from typing import TYPE_CHECKING, NamedTuple

if TYPE_CHECKING:
	from collections.abc import Iterable


class Align(StrEnum):
	TEXT = "---"
	NUMBER = "---:"


class Column(NamedTuple):
	header: str
	align: Align = Align.TEXT


def table(columns: tuple[Column, ...], rows: Iterable[tuple[str, ...]]) -> str:
	r"""A header, its alignment row, and one line per row. Every cell escapes `|` and joins its
	lines, and an empty cell is one space.

	>>> print(table((Column("name"), Column("bytes", Align.NUMBER)), (("a|b", "1,024"), ("", "5"))))
	| name | bytes |
	|---|---:|
	| a\|b | 1,024 |
	| | 5 |
	>>> print(table((Column("a"), Column("b")), (("one\ntwo\r\nthree", "4"),)))
	| a | b |
	|---|---|
	| one two three | 4 |
	>>> print(table((Column(""), Column("")), ()))
	| | |
	|---|---|
	>>> table((Column("a"),), (("1", "2"),))
	Traceback (most recent call last):
	...
	ValueError: zip() argument 2 is longer than argument 1
	"""
	return "\n".join(
		(
			line(column.header for column in columns),
			f"|{'|'.join(column.align for column in columns)}|",
			*(line(cell for _, cell in zip(columns, row, strict=True)) for row in rows),
		)
	)


def line(cells: Iterable[str]) -> str:
	return f"|{'|'.join(f' {" ".join(cell.splitlines()).replace("|", r"\|")} ' if cell else ' ' for cell in cells)}|"
