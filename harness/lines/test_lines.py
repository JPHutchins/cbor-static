lazy from pathlib import Path

import pytest

from harness.lines import Kind, Line, Region, python, rust
from harness.lines.report import TEMPLATES, claimed
from harness.spec_refs import sources
from harness.workspace import ROOT

CODE = Line(Kind.CODE, Region.SOURCE, False)
COMMENT = Line(Kind.COMMENT, Region.SOURCE, False)
DOCTEST = Line(Kind.COMMENT, Region.SOURCE, True)
TEST = Line(Kind.CODE, Region.TEST, False)
TEST_COMMENT = Line(Kind.COMMENT, Region.TEST, False)
KANI = Line(Kind.CODE, Region.KANI, False)


@pytest.mark.parametrize(
	("source", "expected"),
	[
		pytest.param('let s = "// no comment";', (CODE,), id="line comment marker in a string"),
		pytest.param('let s = "/* no comment */";', (CODE,), id="block comment marker in a string"),
		pytest.param("let c = '\"'; // a quote", (CODE,), id="quote in a char"),
		pytest.param('let s = r#"a "// b" c"#;', (CODE,), id="comment marker and quote in a raw string"),
		pytest.param('let s = r"\n// not a comment\n";', (CODE, CODE, CODE), id="multi-line raw string"),
		pytest.param('let s = "a\n\nb";', (CODE, CODE), id="multi-line string with a blank row"),
		pytest.param('#[doc = r"\nx\n"\n]\nfn f() {}', (CODE,) * 5, id="raw string delimiter alone on a row"),
		pytest.param("fn f() {} // after", (CODE,), id="code with a trailing comment"),
		pytest.param(
			"/* a\n/* b */\nc */\nfn f() {}", (COMMENT, COMMENT, COMMENT, CODE), id="nested block comments"
		),
		pytest.param("/* a */ fn f() {}", (CODE,), id="code after a block comment"),
		pytest.param(
			"#[cfg(test)]\nmod t {\n// c\nfn f() {}\n}",
			(TEST, TEST, TEST_COMMENT, TEST, TEST),
			id="cfg test on a module",
		),
		pytest.param("#[cfg(test)]\nfn f() {}\nfn g() {}", (TEST, TEST, CODE), id="cfg test on a fn"),
		pytest.param(
			"#[cfg(test)]\n// c\n#[allow(x)]\nfn f() {}",
			(TEST, TEST_COMMENT, TEST, TEST),
			id="comment between attributes",
		),
		pytest.param('#[cfg(all(test, feature = "x"))]\nfn f() {}', (TEST, TEST), id="all with test"),
		pytest.param('#[cfg(any(test, feature = "x"))]\nfn f() {}', (CODE, CODE), id="any with test"),
		pytest.param("#[cfg(not(test))]\nfn f() {}", (CODE, CODE), id="not test"),
		pytest.param(
			"#[cfg_attr(test, derive(Debug))]\nstruct S;", (CODE, CODE), id="cfg_attr gates nothing"
		),
		pytest.param("#[cfg(kani)]\nmod proofs {\n#[kani::proof]\nfn p() {}\n}", (KANI,) * 5, id="cfg kani"),
		pytest.param(
			"#[cfg(test)]\nmod t {\n#[cfg(kani)]\nfn p() {}\n}", (TEST,) * 5, id="kani inside test is test"
		),
		pytest.param(
			"fn f() {\n#[cfg(test)]\nlet x = 1;\n}", (CODE, TEST, TEST, CODE), id="cfg test on a statement"
		),
		pytest.param(
			"/// a\n/// ```\n/// let x = 1;\n/// ```\n/// b\nfn f() {}",
			(COMMENT, DOCTEST, DOCTEST, DOCTEST, COMMENT, CODE),
			id="doc comment fences",
		),
		pytest.param("//! ```\n//! x\n//! ```", (DOCTEST,) * 3, id="inner doc comment fences"),
		pytest.param("// ```\n// x\n// ```", (COMMENT,) * 3, id="plain comment fences are no doctest"),
		pytest.param(
			"/// ```\n/// x\nfn f() {}\n/// y\nfn g() {}",
			(DOCTEST, DOCTEST, CODE, COMMENT, CODE),
			id="an unclosed fence ends with its doc comment",
		),
		pytest.param(
			"/// ```\n/// let x = 1;\n\n/// let y = 2;\n/// ```\n/// prose\nfn f() {}",
			(DOCTEST, DOCTEST, DOCTEST, DOCTEST, COMMENT, CODE),
			id="a blank row inside a fence",
		),
		pytest.param(
			"/// ```\n// note\n#[inline]\n/// x\n/// ```\n/// prose\nfn f() {}",
			(DOCTEST, COMMENT, CODE, DOCTEST, DOCTEST, COMMENT, CODE),
			id="a comment and an attribute inside a fence",
		),
		pytest.param(
			"fn f(x: u8) {\nmatch x {\n#[cfg(test)]\n0 => {\ng();\n}\n_ => {}\n}\n}",
			(CODE, CODE, TEST, TEST, TEST, TEST, CODE, CODE, CODE),
			id="cfg test on a match arm",
		),
		pytest.param(
			"fn f() {\nS {\n#[cfg(test)]\nx: g(\n1,\n),\n};\n}",
			(CODE, CODE, TEST, TEST, TEST, TEST, CODE, CODE),
			id="cfg test on a field initializer",
		),
		pytest.param("#![cfg(test)]\nfn f() {}", (TEST, TEST), id="inner cfg test on a file"),
		pytest.param(
			"mod m {\n#![cfg(kani)]\nfn f() {}\n}\nfn g() {}",
			(KANI,) * 4 + (CODE,),
			id="inner cfg kani on a module",
		),
		pytest.param("#[cfg(any(test, kani))]\nfn f() {}", (TEST, TEST), id="any of test and kani"),
		pytest.param("#[cfg(true)]\nfn f() {}", (CODE, CODE), id="a boolean literal predicate"),
		pytest.param('#[cfg(version("1.80"))]\nfn f() {}', (CODE, CODE), id="a version predicate"),
	],
)
def test_rust_lines(source: str, expected: tuple[Line, ...]) -> None:
	assert rust.lines(source.encode()) == expected


def test_rust_refuses_what_it_cannot_parse() -> None:
	with pytest.raises(ValueError, match="cannot parse"):
		rust.lines(b"fn f( {")


@pytest.mark.parametrize(
	("files", "expected"),
	[
		pytest.param(
			{
				"lib.rs": "mod a;\n#[cfg(test)]\nmod tests;",
				"a.rs": "mod b;",
				"a/b.rs": "",
				"tests.rs": "mod c;",
				"tests/c.rs": "",
			},
			{
				"lib.rs": Region.SOURCE,
				"a.rs": Region.SOURCE,
				"a/b.rs": Region.SOURCE,
				"tests.rs": Region.TEST,
				"tests/c.rs": Region.TEST,
			},
			id="cfg test on mod x reaches its files",
		),
		pytest.param(
			{"lib.rs": "mod a;", "a/mod.rs": "#[cfg(kani)]\nmod proofs;", "a/proofs.rs": ""},
			{"lib.rs": Region.SOURCE, "a/mod.rs": Region.SOURCE, "a/proofs.rs": Region.KANI},
			id="mod.rs and cfg kani",
		),
		pytest.param(
			{"lib.rs": '#[cfg(test)]\n#[path = "elsewhere/x.rs"]\nmod x;', "elsewhere/x.rs": ""},
			{"lib.rs": Region.SOURCE, "elsewhere/x.rs": Region.TEST},
			id="path attribute",
		),
		pytest.param(
			{"lib.rs": "mod outer {\n#[cfg(test)]\nmod inner;\n}", "outer/inner.rs": ""},
			{"lib.rs": Region.SOURCE, "outer/inner.rs": Region.TEST},
			id="mod x inside an inline module",
		),
		pytest.param(
			{
				"lib.rs": '#[path = "elsewhere/x.rs"]\nmod x;',
				"elsewhere/x.rs": "mod y;",
				"elsewhere/y.rs": "",
			},
			{"lib.rs": Region.SOURCE, "elsewhere/x.rs": Region.SOURCE, "elsewhere/y.rs": Region.SOURCE},
			id="a path file keeps its mod x files beside it",
		),
		pytest.param(
			{
				"lib.rs": "mod a;",
				"a/mod.rs": '#[cfg(test)]\n#[path = "../shared.rs"]\nmod shared;',
				"shared.rs": "",
			},
			{"lib.rs": Region.SOURCE, "a/mod.rs": Region.SOURCE, "shared.rs": Region.TEST},
			id="a path through a parent directory",
		),
		pytest.param(
			{
				"lib.rs": "mod a;",
				"a.rs": 'mod inline {\n#[path = "other.rs"]\nmod inner;\n}',
				"a/inline/other.rs": "",
			},
			{"lib.rs": Region.SOURCE, "a.rs": Region.SOURCE, "a/inline/other.rs": Region.SOURCE},
			id="a path inside an inline module of a non-mod-rs file",
		),
		pytest.param(
			{"lib.rs": "mod t;", "t.rs": "#![cfg(test)]\nmod u;", "t/u.rs": ""},
			{"lib.rs": Region.SOURCE, "t.rs": Region.TEST, "t/u.rs": Region.TEST},
			id="an inner cfg test reaches the file's modules",
		),
	],
)
def test_rust_crate(tmp_path: Path, files: dict[str, str], expected: dict[str, Region]) -> None:
	for name, source in files.items():
		(tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
		(tmp_path / name).write_text(source)
	assert {
		path.relative_to(tmp_path).as_posix(): region
		for path, region in rust.crate(tmp_path / "lib.rs").items()
	} == expected


def test_every_rust_and_python_file_is_counted_or_a_template() -> None:
	assert {ROOT / path for path in sources(ROOT) if path.endswith((".rs", ".py"))} - {
		file for _, files in claimed(ROOT) for file, _ in files
	} == set(ROOT.glob(TEMPLATES))


@pytest.mark.parametrize(
	("source", "expected"),
	[
		pytest.param("x = '# no comment'", (CODE,), id="comment marker in a string"),
		pytest.param("x = 1  # after", (CODE,), id="code with a trailing comment"),
		pytest.param("# only\n\nx = 1", (COMMENT, CODE), id="comment line and blank line"),
		pytest.param(
			'x = """\n# no comment\n"""', (CODE, CODE, CODE), id="multi-line string that is no docstring"
		),
		pytest.param(
			'"""Doc.\n\n>>> 1 + 1\n2\n"""',
			(COMMENT, DOCTEST, DOCTEST, COMMENT),
			id="module docstring with a doctest",
		),
		pytest.param(
			'"""Splits on \\n.\n\n>>> 1 + 1\n2\n"""',
			(COMMENT, DOCTEST, DOCTEST, COMMENT),
			id="an escaped newline before a doctest",
		),
		pytest.param(
			'class C:\n\t"""Doc."""\n\n\tdef f(self) -> None:\n\t\t"""\n\t\t>>> C().f()\n\t\t"""',
			(CODE, COMMENT, CODE, COMMENT, DOCTEST, COMMENT),
			id="class and method docstrings",
		),
	],
)
def test_python_lines(source: str, expected: tuple[Line, ...]) -> None:
	assert python.lines(source) == expected
