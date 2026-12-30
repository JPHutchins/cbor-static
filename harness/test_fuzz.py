import sys
from typing import TYPE_CHECKING

import pytest

from harness.fuzz import app

if TYPE_CHECKING:
	from pathlib import Path


@pytest.mark.parametrize(
	("written", "code"),
	[((), 0), (("cmin.log",), 0), (("crash-0a",), 1), (("timeout-0a",), 1), (("oom-0a", "slow-unit-0b"), 1)],
)
def test_a_fuzz_run_fails_while_libfuzzer_left_an_input(
	tmp_path: Path, capsys: pytest.CaptureFixture[str], written: tuple[str, ...], code: int
) -> None:
	for name in written:
		(tmp_path / name).write_bytes(b"\x00")
	assert app(["findings", str(tmp_path)], result_action="return_value") == code
	assert capsys.readouterr().out == "".join(
		f"fuzz: {tmp_path / name}\n" for name in written if not name.endswith(".log")
	)


def test_a_fuzz_run_that_wrote_no_artifacts_directory_passes(tmp_path: Path) -> None:
	assert app(["findings", str(tmp_path / "none")], result_action="return_value") == 0


def test_seeds_takes_the_directory_fuzzing_writes_its_inputs_to() -> None:
	bound = app.parse_args(["seeds", "serde", "--artifacts", "out"], exit_on_error=False)[1].arguments
	assert (bound["targets"], str(bound["artifacts"])) == (("serde",), "out")


@pytest.mark.parametrize("option", ["--artifacts", "--corpus"])
def test_seeds_makes_the_directory_that_fuzzing_writes_to(
	tmp_path: Path, monkeypatch: pytest.MonkeyPatch, option: str
) -> None:
	monkeypatch.setattr("harness.fuzz.FUZZ_SEEDS", str(tmp_path / "seeds"))
	assert app(["seeds", "edhoc", option, str(tmp_path / "a" / "b")], result_action="return_value") == 0
	assert (tmp_path / "a" / "b").is_dir()


@pytest.mark.parametrize(
	("printed", "code", "passed"),
	[
		("INFO: fuzzed for 900 seconds, wrapping up soon", 0, True),
		("INFO: fuzzed for 900 seconds, wrapping up soon", 77, True),
		("ERROR: The required directory does not exist", 1, False),
		("", 0, True),
	],
)
def test_a_libfuzzer_run_passes_once_it_spent_its_budget_whatever_its_last_job_exited_with(
	capsys: pytest.CaptureFixture[str], printed: str, code: int, passed: bool
) -> None:
	command = (sys.executable, "-c", f"print({printed!r}); raise SystemExit({code})")
	assert app(["budgeted", "--", *command], result_action="return_value") == (0 if passed else code)
	assert capsys.readouterr().out == f"{printed}\n"
