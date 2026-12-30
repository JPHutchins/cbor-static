lazy from pathlib import Path

import pytest

from harness import measure, symbols, unused
from harness.backends.cbor_static import CBOR_STATIC, VARIANTS
from harness.measure import GATE_TARGET, elf_path, swept


@pytest.fixture(autouse=True)
def built(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> list[Path]:
	"""The ELFs that a check has cargo build, in order."""
	elfs: list[Path] = []

	def build(crate: Path, target: str, profile: str, _: tuple[str, ...], target_dir: Path) -> None:
		elfs.append(elf_path(target_dir, target, profile, crate.name))

	monkeypatch.setattr(measure, "HARNESS", tmp_path)
	monkeypatch.setattr(measure, "CRATES", tmp_path / "crates")
	monkeypatch.setattr(measure, "build", build)
	return elfs


def test_gate_builds_the_elfs_that_the_sweep_declares_for_the_variants(built: list[Path]) -> None:
	assert unused.gate() == tuple(built) == swept(VARIANTS, (GATE_TARGET,))


def test_machinery_missing_from_every_elf_it_builds_fails(
	built: list[Path], monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
	def nothing(_: Path) -> frozenset[str]:
		return frozenset()

	monkeypatch.setattr(symbols, "names", nothing)
	assert symbols.machinery() == 1
	assert capsys.readouterr().out.count(" lacks ") == 24
	assert tuple(built) == swept((CBOR_STATIC,), (GATE_TARGET,))
