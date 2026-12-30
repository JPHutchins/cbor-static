lazy from collections.abc import Callable
lazy from pathlib import Path

import pytest

from harness import measure, symbols, unused
from harness.backends.cbor_static import CBOR_STATIC, VARIANTS
from harness.measure import GATE_TARGET, swept
from harness.model import SHAPES


@pytest.fixture(autouse=True)
def harness(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
	monkeypatch.setattr(measure, "HARNESS", tmp_path)


def write(elfs: tuple[Path, ...]) -> None:
	for elf in elfs:
		elf.parent.mkdir(parents=True, exist_ok=True)
		elf.touch()


@pytest.mark.parametrize("shape", SHAPES)
@pytest.mark.parametrize(
	("check", "missing"), [(symbols.machinery, "12 of the 24 ELFs"), (unused.check, "36 of the 72 ELFs")]
)
def test_a_check_after_a_sweep_of_one_shape_is_refused(
	check: Callable[[], object], missing: str, shape: str
) -> None:
	write(tuple(elf for elf in swept(VARIANTS, (GATE_TARGET,)) if elf.name.startswith(f"cs-{shape}-")))
	with pytest.raises(SystemExit, match=rf"{missing} to read are missing.*`camas harness\.sweep`"):
		check()


def test_gate_lists_the_elfs_that_the_sweep_declares_for_the_variants() -> None:
	write(swept(VARIANTS, (GATE_TARGET,)))
	assert unused.gate() == swept(VARIANTS, (GATE_TARGET,))


def test_machinery_missing_from_every_elf_fails(
	monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
	def nothing(_: Path) -> frozenset[str]:
		return frozenset()

	write(swept((CBOR_STATIC,), (GATE_TARGET,)))
	monkeypatch.setattr(symbols, "names", nothing)
	assert symbols.machinery() == 1
	assert capsys.readouterr().out.count(" lacks ") == 24
