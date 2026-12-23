from typing import Final
lazy from collections.abc import Iterator
lazy from pathlib import Path

import pytest

from harness import locks
from harness.measure import write_crate


def lock(*packages: tuple[str, str]) -> str:
	return "version = 4\n" + "".join(
		f'\n[[package]]\nname = "{name}"\nversion = "{version}"\n' for name, version in packages
	)


PINNED: Final = lock(("byteorder", "1.5.0"), ("syn", "2.0.0"), ("syn", "3.0.0"))


@pytest.fixture(autouse=True)
def workspace(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Iterator[None]:
	(tmp_path / "workspace.lock").write_text(PINNED)
	monkeypatch.setattr(locks, "WORKSPACE", tmp_path / "workspace.lock")
	locks.workspace.cache_clear()
	yield
	locks.workspace.cache_clear()


@pytest.mark.parametrize(
	"held",
	[
		None,
		"",
		lock(("byteorder", "1.5.1")),
		lock(("cobs", "0.3.0"), ("byteorder", "1.5.1")),
		lock(("byteorder", "1.5.0"), ("byteorder", "1.5.1")),
	],
	ids=["none", "empty", "drifted", "drifted-beside-its-own", "drifted-beside-the-pinned"],
)
def test_a_crate_whose_lock_is_missing_or_drifted_gets_the_workspaces(
	tmp_path: Path, held: str | None
) -> None:
	if held is not None:
		(tmp_path / "Cargo.lock").write_text(held)
	assert (write_crate(tmp_path, {}) / "Cargo.lock").read_text() == PINNED


def test_a_crate_keeps_a_lock_that_agrees_and_pins_what_the_workspace_lacks(tmp_path: Path) -> None:
	own = lock(("cobs", "0.3.0"), ("syn", "2.0.0"))
	(tmp_path / "Cargo.lock").write_text(own)
	assert (write_crate(tmp_path, {}) / "Cargo.lock").read_text() == own
