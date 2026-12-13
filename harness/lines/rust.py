"""Each non-blank line of Rust source, from tree-sitter's parse: code or comment, inside a doc comment's
code fence or not, and what compiles it.
"""

import os
from itertools import accumulate, groupby, takewhile
from typing import TYPE_CHECKING, Final, NamedTuple
lazy from pathlib import Path

import tree_sitter_rust
from tree_sitter import Language, Node, Parser

from harness.lines import Kind, Line, Region, Rows, classified

if TYPE_CHECKING:
	from collections.abc import Iterable, Iterator

PARSER: Final = Parser(Language(tree_sitter_rust.language()))
COMMENTS: Final = frozenset({"line_comment", "block_comment"})
LITERALS: Final = frozenset({"string_literal", "raw_string_literal", "char_literal"})
OUTER_DOC: Final = "outer_doc_comment_marker"
INNER_DOC: Final = "inner_doc_comment_marker"
BODIES: Final = frozenset({"declaration_list", "block"})
FENCE: Final = "```"
NARROWS: Final = (
	(Region.TEST, frozenset({"test"})),
	(Region.KANI, frozenset({"kani"})),
	(Region.TEST, frozenset({"test", "kani"})),
)


class Name(NamedTuple):
	name: str


class Opaque(NamedTuple):
	"""A predicate that names no build on its own: `key = "value"`, `true`, `version(..)`."""

	text: str


class All(NamedTuple):
	of: tuple[Predicate, ...]


class AnyOf(NamedTuple):
	of: tuple[Predicate, ...]


class Not(NamedTuple):
	of: tuple[Predicate, ...]


type Predicate = Name | Opaque | All | AnyOf | Not


class Module(NamedTuple):
	"""A crate's file, what compiles it, and the directory its own `mod name;` files are in."""

	file: Path
	region: Region
	directory: Path


def lines(source: bytes, region: Region = Region.SOURCE) -> tuple[Line, ...]:
	r"""The non-blank lines of `source`, a file `region` compiles.

	>>> for line in lines(b'fn f() {} // c\n\n/// d\n#[cfg(test)]\nmod t {}\n'):
	...     print(*line)
	code source False
	comment source False
	code test False
	code test False
	"""
	root = parsed(source)
	return classified(
		source.decode(),
		Rows(
			frozenset(rows(tokens(root), Kind.CODE)),
			frozenset(rows(tokens(root), Kind.COMMENT)),
			doctests(root, source.decode().split("\n")),
		),
		{row: inner for span, inner in gates(root, narrowed(region, inner_attributes(root))) for row in span},
		narrowed(region, inner_attributes(root)),
	)


def crate(root: Path) -> dict[Path, Region]:
	"""Every file of the crate rooted at `root`, reached through its `mod` items, and what compiles it."""

	def walk(module: Module) -> Iterator[tuple[Path, Region]]:
		tree = parsed(module.file.read_bytes())
		region = narrowed(module.region, inner_attributes(tree))
		yield module.file, region
		for child in modules(tree, module.file.parent, module.directory, region):
			yield from walk(child)

	return dict(walk(Module(root, Region.SOURCE, root.parent)))


def modules(node: Node, here: Path, directory: Path, region: Region) -> Iterator[Module]:
	"""The file each `mod name;` among `node`'s items declares. A `#[path]` is relative to `here`, and
	the file it names keeps its own `mod name;` files beside it, as a `mod.rs` does.
	"""
	for preceding, item in attributed(node.children):
		if item.type == "mod_item":
			inner = narrowed(region, (*outer(preceding), *own(item)))
			name = text(item.child_by_field_name("name"))
			match item.child_by_field_name("body"), path(outer(preceding)):
				case Node() as body, str(declared):
					yield from modules(body, normal(here / declared), normal(here / declared), inner)
				case Node() as body, None:
					yield from modules(body, directory / name, directory / name, inner)
				case None, str(declared):
					yield Module(normal(here / declared), inner, normal(here / declared).parent)
				case None, None:
					yield Module(
						directory / f"{name}.rs"
						if (directory / f"{name}.rs").is_file()
						else directory / name / "mod.rs",
						inner,
						directory / name,
					)


def normal(path: Path) -> Path:
	"""
	>>> normal(Path("src/a/../shared.rs"))
	PosixPath('src/shared.rs')
	"""
	return Path(os.path.normpath(path))


def parsed(source: bytes) -> Node:
	"""
	Raises:
		ValueError: tree-sitter-rust parses part of `source` as an error.
	"""
	root = PARSER.parse(source).root_node
	if root.has_error:
		raise ValueError(f"tree-sitter-rust cannot parse it: {root}")
	return root


def tokens(node: Node) -> Iterator[tuple[Kind, Node]]:
	"""Each comment and literal, whole, and each other leaf of `node`'s tree: a raw string's delimiters
	are no node of their own.
	"""
	match node.type:
		case comment if comment in COMMENTS:
			yield Kind.COMMENT, node
		case literal if literal in LITERALS or not node.children:
			yield Kind.CODE, node
		case _:
			for child in node.children:
				yield from tokens(child)


def rows(found: Iterable[tuple[Kind, Node]], kind: Kind) -> Iterator[int]:
	return (row for each, node in found if each is kind for row in spanned(node))


def spanned(node: Node) -> range:
	"""The rows `node` covers. A line comment ends at the start of the next row, which it doesn't cover."""
	return range(
		node.start_point.row,
		node.end_point.row
		if node.end_point.column == 0 and node.end_point.row > node.start_point.row
		else node.end_point.row + 1,
	)


def gates(node: Node, region: Region) -> Iterator[tuple[range, Region]]:
	"""The rows of each item a `cfg` gates to tests or Kani, from its first outer attribute to its end."""
	for preceding, item in attributed(node.children):
		inner = narrowed(region, (*outer(preceding), *own(item)))
		if inner is not region:
			yield range(next(iter(outer(preceding)), item).start_point.row, item.end_point.row + 1), inner
		yield from gates(item, inner)


def attributed(children: Iterable[Node]) -> Iterator[tuple[tuple[Node, ...], Node]]:
	"""Each item among `children`, with the attributes and comments between it and the item before."""
	ordered = tuple(children)
	items = tuple(
		index
		for index, child in enumerate(ordered)
		if child.type != "attribute_item" and child.type not in COMMENTS
	)
	return (
		(ordered[start:end], ordered[end])
		for start, end in zip((0, *(index + 1 for index in items)), items, strict=False)
	)


def outer(preceding: tuple[Node, ...]) -> tuple[Node, ...]:
	return tuple(node for node in preceding if node.type == "attribute_item")


def own(item: Node) -> tuple[Node, ...]:
	"""The attributes `item` holds itself: those it starts with, as a match arm or a field initializer
	does, and the inner attributes of its body.
	"""
	return (
		*takewhile(lambda child: child.type == "attribute_item", item.children),
		*(attribute for body in item.children if body.type in BODIES for attribute in inner_attributes(body)),
	)


def inner_attributes(node: Node) -> tuple[Node, ...]:
	return tuple(child for child in node.children if child.type == "inner_attribute_item")


def narrowed(region: Region, attributes: tuple[Node, ...]) -> Region:
	"""The region a `cfg` among `attributes` narrows `region` to. What only tests, only Kani, or only
	the two compile is not source; the outermost gate wins, so a test module's Kani proof is test code.
	"""
	return next(
		(
			narrow
			for narrow, names in NARROWS
			if region is Region.SOURCE
			and any(requires(predicate, names) for attribute in attributes for predicate in cfg(attribute))
		),
		region,
	)


def cfg(attribute: Node) -> tuple[Predicate, ...]:
	r"""
	>>> cfg(parsed(b'#[cfg(any(true, feature = "x", version("1.80")))]\nfn f() {}').children[0])
	(AnyOf(of=(Opaque(text='true'), Opaque(text='feature = "x"'), Opaque(text='version ("1.80")'))),)
	"""
	match attribute.named_children:
		case [Node(type="attribute") as inner]:
			match inner.named_children:
				case [Node(type="identifier") as name, Node(type="token_tree") as tree] if (
					text(name) == "cfg"
				):
					return listed(tree)
	return ()


def path(attributes: tuple[Node, ...]) -> str | None:
	"""The file a `#[path]` among `attributes` names."""
	for attribute in attributes:
		match attribute.named_children:
			case [Node(type="attribute") as inner]:
				match inner.named_children:
					case [Node(type="identifier") as name, Node(type="string_literal") as value] if (
						text(name) == "path"
					):
						return text(value)[1:-1]
	return None


def listed(tree: Node) -> tuple[Predicate, ...]:
	"""The comma-separated predicates inside a token tree's parentheses."""
	return tuple(
		predicate(tuple(group))
		for separator, group in groupby(tree.children[1:-1], key=lambda node: node.type == ",")
		if not separator
	)


def predicate(group: tuple[Node, ...]) -> Predicate:
	match group:
		case (Node(type="identifier") as name,):
			return Name(text(name))
		case (Node(type="identifier") as name, Node(type="token_tree") as tree) if text(name) == "all":
			return All(listed(tree))
		case (Node(type="identifier") as name, Node(type="token_tree") as tree) if text(name) == "any":
			return AnyOf(listed(tree))
		case (Node(type="identifier") as name, Node(type="token_tree") as tree) if text(name) == "not":
			return Not(listed(tree))
	return Opaque(" ".join(map(text, group)))


def requires(predicate: Predicate, names: frozenset[str]) -> bool:
	"""Whether `predicate` holds only where one of `names` is set.

	>>> test, kani = Name("test"), Name("kani")
	>>> [requires(p, frozenset({"test"})) for p in (test, All((test, Opaque("feature"))), AnyOf((test, Name("x"))), Not((test,)))]
	[True, True, False, False]
	>>> requires(AnyOf((test, kani)), frozenset({"test"})), requires(AnyOf((test, kani)), frozenset({"test", "kani"}))
	(False, True)
	"""
	match predicate:
		case Name(name=given):
			return given in names
		case All(of=of):
			return any(requires(each, names) for each in of)
		case AnyOf(of=of):
			return bool(of) and all(requires(each, names) for each in of)
		case Opaque() | Not():
			return False


def doctests(root: Node, source: list[str]) -> frozenset[int]:
	"""The rows of a doc comment's code fences and the code between them."""
	return frozenset(row for block in documented(root) for row, inside in fenced(block, source) if inside)


def documented(node: Node) -> Iterator[tuple[int, ...]]:
	"""The rows of each doc comment in `node`'s tree, as rustdoc joins them: a module's inner doc
	comments, and the outer ones before each item, past blank rows, attributes and other comments.
	"""
	yield tuple(row for child in node.children if marked(child, INNER_DOC) for row in spanned(child))
	for preceding, item in attributed(node.children):
		yield tuple(row for child in preceding if marked(child, OUTER_DOC) for row in spanned(child))
		yield from documented(item)


def marked(node: Node, marker: str) -> bool:
	return node.type in COMMENTS and any(child.type == marker for child in node.children)


def fenced(block: tuple[int, ...], source: list[str]) -> Iterator[tuple[int, bool]]:
	"""Each row of one doc comment, and whether it is a code fence or lies between two: an odd number
	of fences above it.
	"""
	fences = tuple(source[row].strip().lstrip("/!*").strip().startswith(FENCE) for row in block)
	return (
		(row, fence or above % 2 == 1)
		for row, fence, above in zip(block, fences, accumulate(fences, initial=0), strict=False)
	)


def text(node: Node | None) -> str:
	return (node.text or b"").decode() if node else ""
