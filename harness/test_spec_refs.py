import os
import subprocess
lazy from pathlib import Path

import pytest

from harness import spec_refs
from harness.spec_refs import cited_in, references, sources


@pytest.fixture(autouse=True)
def outside_any_repository(monkeypatch: pytest.MonkeyPatch) -> None:
	for variable in filter(lambda name: name.startswith("GIT_"), tuple(os.environ)):
		monkeypatch.delenv(variable)


@pytest.mark.parametrize(
	("line", "cited"),
	[
		(f"/// Bounded by the trait (R-{127}).", (f"R-{127}",)),
		(f'help="R-{101}, R-{135}: every pattern"', (f"R-{101}", f"R-{135}")),
		(f"R-{101}/R-{135}", (f"R-{101}", f"R-{135}")),
		(f"R-{302}'s corpus", (f"R-{302}",)),
		(f"(D-{16})", (f"D-{16}",)),
		(f"(D-{14}a, D-{14}b)", (f"D-{14}a", f"D-{14}b")),
		(f"(#5 Q{9}, Q{10})", (f"Q{9}", f"Q{10}")),
		(f"Q-{7}", (f"Q-{7}",)),
		(f"answer Q-{'X'}", (f"Q-{'X'}",)),
		(f"[Q{5}]", (f"Q{5}",)),
		(f"harness.r{121}", (f"r{121}",)),
		(f'"r{121}-control"', (f"r{121}",)),
		(f"fn the_r{301}_ledger()", (f"r{301}",)),
		(f"R{301}", (f"R{301}",)),
		(f"r-{121}", (f"r-{121}",)),
		(f"struct R{121}Control", (f"R{121}",)),
		(f"per D{21}, sorted", (f"D{21}",)),
		(f"const D{21}_TABLES", (f"D{21}",)),
		(f"D{11}Order", (f"D{11}",)),
		(f"Q{33}_ORDER", (f"Q{33}",)),
		(f"d0{6} and passed", (f"d0{6}",)),
	],
)
def test_a_tracker_reference_is_caught(line: str, cited: tuple[str, ...]) -> None:
	assert cited_in(line) == cited


@pytest.mark.parametrize(
	"line",
	[
		'"D100", "D417", "PLR0917", "RUF012", "E0599"',
		"RFC 8949 §3.4.5.1",
		"#6.61(COSE_Tagged_Message)",
		"see https://github.com/JPHutchins/cbor-static/issues/25",
		"ldr r0, [r12]",
		"vmov d16, d31",
		"tag heads `d8 18` and `d9 d9f7`",
		"h'd06f'",
		"0xd06",
		"impl<Q: Sized, R, D> From<Q>",
		"a Q1.15 sample",
		"sha256-Q12/bcR+Q5/D=",
		"sha256-Ab+r123/x/d07+yz=",
		"SR-303",
		"R-1234",
		"D-Bus",
	],
)
def test_a_lookalike_passes(line: str) -> None:
	assert cited_in(line) == ()


@pytest.mark.parametrize("name", ["d21_offsets", "d99", "the_q5_answer"])
def test_a_lowercase_id_that_could_be_an_arm_register_passes(name: str) -> None:
	assert cited_in(name) == ()


@pytest.mark.parametrize("name", ["r121control", "r009abc"])
def test_an_id_run_together_with_lower_case_letters_or_hex_digits_passes(name: str) -> None:
	assert cited_in(name) == ()


@pytest.mark.parametrize("name", [f"Q{15}", f"Q{31}", f"D{16}"])
def test_an_upper_case_format_or_register_is_taken_for_an_id(name: str) -> None:
	assert cited_in(name) == (name,)


@pytest.mark.parametrize("suffix", spec_refs.SOURCES)
@pytest.mark.parametrize("added", [True, False])
def test_a_planted_reference_fails(
	tmp_path: Path,
	monkeypatch: pytest.MonkeyPatch,
	capsys: pytest.CaptureFixture[str],
	suffix: str,
	added: bool,
) -> None:
	subprocess.run(("git", "init", "-q"), cwd=tmp_path, check=True)
	monkeypatch.setattr(spec_refs, "ROOT", tmp_path)
	assert spec_refs.main() == 0
	path = suffix.replace("*", "planted")
	(tmp_path / path).write_text(f"\n# D-{11}b\n")
	if added:
		subprocess.run(("git", "add", path), cwd=tmp_path, check=True)
	assert spec_refs.main() == 1
	assert f"{path}:2: D-{11}b" in capsys.readouterr().out


def test_a_file_named_after_a_reference_is_caught() -> None:
	assert [str(found) for found in references(f"harness/r{121}.py", "")] == [f"harness/r{121}.py: r{121}"]


def test_a_file_git_ignores_or_no_longer_has_is_not_read(tmp_path: Path) -> None:
	subprocess.run(("git", "init", "-q"), cwd=tmp_path, check=True)
	for name in ("kept.rs", "ignored.rs", "deleted.rs", "notes.md"):
		(tmp_path / name).touch()
	(tmp_path / ".gitignore").write_text("ignored.rs\n")
	subprocess.run(("git", "add", "deleted.rs"), cwd=tmp_path, check=True)
	(tmp_path / "deleted.rs").unlink()
	assert sources(tmp_path) == ("kept.rs",)
