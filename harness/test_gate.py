import csv
lazy from pathlib import Path
lazy from types import ModuleType

import pytest

from harness import feature_costs, gate
from harness.gate import load
from harness.measure import COUNTS, GATE_TARGET, INFORMATIONAL_TARGET, PROFILES, SWEPT, Measurement
from harness.model import SHAPES
from harness.sweep import results_path


def write(path: Path, backend: str, shape: str, target: str) -> None:
	with path.open("w", newline="") as handle:
		writer = csv.writer(handle)
		writer.writerow(Measurement._fields)
		writer.writerow(Measurement(backend, shape, target, "release", 1, 1000, 900, "rustc"))


@pytest.mark.parametrize(
	("target", "shape", "backend"),
	[
		(GATE_TARGET, "flat32", "cbor-static-array-slice"),
		(GATE_TARGET, "flat", "cbor-static-args32"),
		(INFORMATIONAL_TARGET, "flat", "postcard"),
		("riscv32imc-unknown-none-elf", "flat", "cbor-static"),
	],
)
def test_a_result_no_sweep_declares_is_not_loaded(
	tmp_path: Path, target: str, shape: str, backend: str
) -> None:
	write(results_path(GATE_TARGET, "flat", "cbor-static", tmp_path), "cbor-static", "flat", GATE_TARGET)
	write(results_path(target, shape, backend, tmp_path), backend, shape, target)
	assert [(m.backend, m.shape, m.target) for m in load(tmp_path)] == [("cbor-static", "flat", GATE_TARGET)]


def test_a_declared_result_on_the_informational_target_is_loaded(tmp_path: Path) -> None:
	write(
		results_path(INFORMATIONAL_TARGET, "rich", "cbor-static", tmp_path),
		"cbor-static",
		"rich",
		INFORMATIONAL_TARGET,
	)
	assert [m.target for m in load(tmp_path)] == [INFORMATIONAL_TARGET]


@pytest.mark.parametrize("targets", [(GATE_TARGET,), (GATE_TARGET, INFORMATIONAL_TARGET)])
@pytest.mark.parametrize("check", [gate, feature_costs])
def test_results_that_lack_a_declared_count_are_refused(
	check: ModuleType, targets: tuple[str, ...], monkeypatch: pytest.MonkeyPatch
) -> None:
	def without_the_last_count() -> list[Measurement]:
		return [
			Measurement(backend, shape, target, profile, count, 1000, 900, "rustc")
			for target in targets
			for backend in SWEPT[target]
			for shape in SHAPES
			for profile in PROFILES
			for count in COUNTS
		][:-1]

	monkeypatch.setattr(check, "load", without_the_last_count)
	with pytest.raises(
		SystemExit, match=rf"^1 of the \d+ results to read are missing, such as {targets[-1]}/.*n32's"
	):
		check.main()
