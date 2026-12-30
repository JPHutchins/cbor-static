import sys
from typing import Final
lazy from collections.abc import Iterator
lazy from pathlib import Path

import pytest

from harness import locks
from harness.backends.backend import ROOT
from harness.measure import cargo, write_crate


def lock(*packages: tuple[str, str]) -> str:
	return "version = 4\n" + "".join(
		f'\n[[package]]\nname = "{name}"\nversion = "{version}"\n' for name, version in packages
	)


PINNED: Final = lock(("byteorder", "1.5.0"), ("syn", "2.0.0"), ("syn", "3.0.0"))
UNPINNED: Final = (
	lock(("byteorder", "1.5.0"), ("cobs", "0.3.0"))
	+ 'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
)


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
		PINNED[:-20],
		lock(("byteorder", "1.5.0"), ("syn", "2.0.0")).removesuffix('version = "2.0.0"\n'),
		lock(("byteorder", "1.5.1")),
		lock(("cobs", "0.3.0"), ("byteorder", "1.5.1")),
		lock(("byteorder", "1.5.0"), ("byteorder", "1.5.1")),
		UNPINNED,
	],
	ids=[
		"none",
		"empty",
		"cut-off-in-a-line",
		"cut-off-in-a-package",
		"drifted",
		"drifted-beside-its-own",
		"drifted-beside-the-pinned",
		"unpinned",
	],
)
def test_a_crate_whose_lock_is_missing_unreadable_or_drifted_gets_the_workspaces(
	tmp_path: Path, held: str | None
) -> None:
	if held is not None:
		(tmp_path / "Cargo.lock").write_text(held)
	assert (write_crate(tmp_path, {}) / "Cargo.lock").read_text() == PINNED


def test_a_crate_keeps_a_lock_that_agrees_and_holds_packages_without_a_source(tmp_path: Path) -> None:
	own = lock(("cobs", "0.3.0"), ("syn", "2.0.0"))
	(tmp_path / "Cargo.lock").write_text(own)
	assert (write_crate(tmp_path, {}) / "Cargo.lock").read_text() == own


def depending_on(root: Path, version: str) -> Path:
	"""A crate beside a `byteorder` of its own at `version`, which cargo resolves without the network."""
	for name, manifest in (
		("byteorder", f'version = "{version}"'),
		("generated", '[dependencies]\nbyteorder = { path = "../byteorder" }\n[workspace]'),
	):
		write_crate(
			root / name,
			{
				"Cargo.toml": f'[package]\nname = "{name}"\nedition = "2024"\n{manifest}\n',
				"src/lib.rs": "",
				"rust-toolchain.toml": (ROOT / "rust-toolchain.toml").read_text(),
			},
		)
	return root / "generated"


def test_a_build_that_leaves_the_pinned_versions_fails(tmp_path: Path) -> None:
	with pytest.raises(SystemExit) as refused:
		cargo(depending_on(tmp_path, "9.9.9"), ("build",), tmp_path / "target")
	assert (
		refused.value.code
		== "generated: Cargo.lock holds byteorder at 9.9.9, not one of ('byteorder at 1.5.0',)"
	)


def test_a_build_on_the_pinned_versions_passes(tmp_path: Path) -> None:
	cargo(depending_on(tmp_path, "1.5.0"), ("build",), tmp_path / "target")


def stand_in(root: Path, script: str, monkeypatch: pytest.MonkeyPatch) -> None:
	"""Has `cargo` run `script`, from the crate it builds."""
	(root / "bin").mkdir()
	(root / "bin" / "cargo").write_text(f"#!{sys.executable}\nfrom pathlib import Path\n{script}")
	(root / "bin" / "cargo").chmod(0o755)
	monkeypatch.setenv("PATH", str(root / "bin"))


def test_a_build_on_a_registry_package_that_the_workspaces_lock_lacks_fails(
	tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
	stand_in(tmp_path, f"Path('Cargo.lock').write_text({UNPINNED!r})\n", monkeypatch)
	with pytest.raises(SystemExit) as refused:
		cargo(write_crate(tmp_path / "generated", {"src/lib.rs": ""}), ("build",), tmp_path / "target")
	assert refused.value.code == (
		"generated: Cargo.lock holds cobs at 0.3.0 from registry+https://github.com/rust-lang/crates.io-index, "
		"which the workspace's lacks: pin it in cbor-static-conformance/Cargo.toml"
	)


def test_a_crate_that_gains_a_dependency_builds_again_from_the_workspaces_lock(
	tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
	"""The stand-in for cargo adds the newest byteorder to a lock that lacks it, as cargo does."""
	stand_in(
		tmp_path,
		"with Path('runs').open('a') as runs:\n"
		"\truns.write('pinned\\n' if '1.5.0' in Path('Cargo.lock').read_text() else 'own\\n')\n"
		'if "byteorder" not in Path("Cargo.lock").read_text():\n'
		f"\tPath('Cargo.lock').write_text({lock(('byteorder', '1.5.1'))!r})\n",
		monkeypatch,
	)
	(tmp_path / "Cargo.lock").write_text(lock(("cobs", "0.3.0")))
	cargo(write_crate(tmp_path, {}), ("build",), tmp_path / "target")
	assert (tmp_path / "runs").read_text().splitlines() == ["own", "pinned"]


def test_a_failed_build_exits_with_cargos_code(tmp_path: Path) -> None:
	crate = depending_on(tmp_path, "1.5.0")
	(crate / "src" / "lib.rs").write_text("fn")
	with pytest.raises(SystemExit) as failed:
		cargo(crate, ("build",), tmp_path / "target")
	assert failed.value.code == 101
