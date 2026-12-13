"""Each non-blank line of Python source: code, or a comment or docstring, and whether it belongs to a
doctest example.
"""

import ast
import doctest
import io
import re
import tokenize
from typing import TYPE_CHECKING, Final

from harness.lines import Line, Region, Rows, classified

if TYPE_CHECKING:
	from collections.abc import Iterator

LAYOUT: Final = frozenset(
	{tokenize.COMMENT, tokenize.NL, tokenize.NEWLINE, tokenize.INDENT, tokenize.DEDENT, tokenize.ENDMARKER}
)
PARSER: Final = doctest.DocTestParser()
QUOTES: Final = re.compile(r"\A[rRuU]?(\"{3}|'{3}|\"|')|(\"{3}|'{3}|\"|')\Z")


def lines(source: str, region: Region = Region.SOURCE) -> tuple[Line, ...]:
	r"""The non-blank lines of `source`, a file `region` holds.

	>>> for line in lines("def f() -> int:\n\t'''Doc.\n\n\t>>> f()\n\t1\n\t'''\n\treturn 1  # one\n# end\n"):
	...     print(*line)
	code source False
	comment source False
	comment source True
	comment source True
	comment source False
	code source False
	comment source False
	"""
	documented = tuple(docstrings(ast.parse(source)))
	tokens = tuple(tokenize.generate_tokens(io.StringIO(source).readline))
	starts = frozenset((node.lineno, node.col_offset) for node in documented)
	return classified(
		source,
		Rows(
			frozenset(
				row
				for token in tokens
				if token.type not in LAYOUT and token.start not in starts
				for row in range(token.start[0] - 1, token.end[0])
			),
			frozenset(
				row
				for token in tokens
				if token.type == tokenize.COMMENT
				for row in range(token.start[0] - 1, token.end[0])
			)
			| frozenset(
				row for node in documented for row in range(node.lineno - 1, node.end_lineno or node.lineno)
			),
			frozenset(row for node in documented for row in examined(source, node)),
		),
		{},
		region,
	)


def docstrings(module: ast.Module) -> Iterator[ast.Constant]:
	"""The docstring of the module and of each class and function in it."""
	return (
		first.value
		for node in ast.walk(module)
		if isinstance(node, ast.Module | ast.ClassDef | ast.FunctionDef | ast.AsyncFunctionDef)
		and node.body
		and isinstance(first := node.body[0], ast.Expr)
		and isinstance(first.value, ast.Constant)
		and isinstance(first.value.value, str)
	)


def examined(source: str, docstring: ast.Constant) -> Iterator[int]:
	r"""The rows of each doctest example in `docstring`: its source and the output it expects. They are
	read from the docstring as written, where an escape such as `\n` adds no row.

	>>> source = "def f() -> int:\n\t'''Splits on \\n.\n\n\t>>> f()\n\t1\n\t'''\n\treturn 1\n"
	>>> sorted(examined(source, next(docstrings(ast.parse(source)))))
	[3, 4]
	"""
	return (
		docstring.lineno - 1 + example.lineno + offset
		for example in PARSER.get_examples(QUOTES.sub("", ast.get_source_segment(source, docstring) or ""))
		for offset in range(example.source.count("\n") + example.want.count("\n"))
	)
