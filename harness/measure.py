"""Write a generated crate, build it for a bare-metal target, and measure its flash."""

import os
import subprocess
from functools import partial
from types import MappingProxyType
from typing import TYPE_CHECKING, Final, NamedTuple

from harness import locks
from harness.backends import BACKENDS
from harness.backends.backend import ROOT
from harness.backends.cbor_static import CBOR_STATIC
from harness.backends.minicbor import MINICBOR_HAND_TEXTKEYS
from harness.elf import sizes
from harness.generate import crate_name, render_crate
from harness.llvm import rustc
from harness.locks import Lock
from harness.model import SHAPES

if TYPE_CHECKING:
	from collections.abc import Iterator, Mapping
	from pathlib import Path

	from harness.backends.backend import Backend

HARNESS: Final = ROOT / "target" / "harness"
CRATES: Final = HARNESS / "crates"
PROFILES: Final = ("release", "release-s")
COUNTS: Final = (1, 2, 4, 8, 16, 32)
GATE_TARGET: Final = "thumbv7m-none-eabi"
INFORMATIONAL_TARGET: Final = "thumbv6m-none-eabi"
SWEPT: Final[Mapping[str, tuple[str, ...]]] = {
	GATE_TARGET: tuple(BACKENDS),
	INFORMATIONAL_TARGET: (CBOR_STATIC.name, MINICBOR_HAND_TEXTKEYS.name),
}
MANGLING: Final = ("-C", "symbol-mangling-version=v0")


class Measurement(NamedTuple):
	backend: str
	shape: str
	target: str
	profile: str
	message_count: int
	flash: int
	research: int
	rustc: str


def measure(backend: Backend, shape: str, target: str, profile: str, count: int) -> Measurement:
	measured = sizes(built(backend, shape, target, profile, count))
	return Measurement(
		backend=backend.name,
		shape=shape,
		target=target,
		profile=profile,
		message_count=count,
		flash=measured.flash,
		research=measured.research,
		rustc=rustc(crate_dir(backend, shape, target, count), "-V"),
	)


def built(backend: Backend, shape: str, target: str, profile: str, count: int) -> Path:
	"""The ELF of one swept firmware, which cargo builds again if anything it is made from changed."""
	build(
		write_crate(crate_dir(backend, shape, target, count), render_crate(backend, count, shape)),
		target,
		profile,
		backend.rustflags,
		target_dir(backend.name, shape, target),
	)
	return swept_elf(backend, shape, target, profile, count)


def crate_dir(backend: Backend, shape: str, target: str, count: int) -> Path:
	return CRATES / target / crate_name(shape, backend, count)


def write_crate(root: Path, files: dict[str, str]) -> Path:
	for relative, content in files.items():
		(root / relative).parent.mkdir(parents=True, exist_ok=True)
		if not (root / relative).is_file() or (root / relative).read_text() != content:
			(root / relative).write_text(content)
	if not usable_lock(root):
		seed(root)
	return root


def usable_lock(crate: Path) -> bool:
	"""Whether the crate's lock is there, can be read, and agrees with the workspace's."""
	pinned = locks.workspace()
	try:
		return not locks.drifted(pinned, Lock.read(crate / "Cargo.lock"))
	except FileNotFoundError, ValueError:
		return False


def seed(crate: Path) -> None:
	(crate / "Cargo.lock").write_text(locks.WORKSPACE.read_text())


def drifted(crate: Path) -> tuple[str, ...]:
	return locks.drifted(locks.workspace(), Lock.read(crate / "Cargo.lock"))


def build(crate: Path, target: str, profile: str, rustflags: tuple[str, ...], target_dir: Path) -> None:
	cargo(
		crate,
		("build", "--target", target, "--profile", profile),
		target_dir,
		{"CARGO_ENCODED_RUSTFLAGS": "\x1f".join((*MANGLING, *rustflags))},
	)


def cargo(
	crate: Path, arguments: tuple[str, ...], target_dir: Path, env: Mapping[str, str] = MappingProxyType({})
) -> None:
	"""
	Raises:
		SystemExit: cargo failed, or left the crate's lock drifted from the workspace's.
	"""
	code = run_pinned(
		crate,
		("cargo", arguments[0], "--quiet", *arguments[1:]),
		{**os.environ, "CARGO_TARGET_DIR": str(target_dir), **env},
	)
	if packages := drifted(crate):
		raise SystemExit("\n".join(f"{crate.name}: Cargo.lock holds {package}" for package in packages))
	if code:
		raise SystemExit(code)


def run_pinned(crate: Path, command: tuple[str, ...], env: Mapping[str, str]) -> int:
	"""A crate that kept its own lock drifts when it gains a dependency, as cargo takes the newest version
	of what the lock lacks: the command runs again, from the workspace's lock.
	"""
	run = partial(subprocess.run, command, cwd=crate, check=False, env=env)
	code = run().returncode
	if not drifted(crate):
		return code
	seed(crate)
	return run().returncode


def elf_path(target_dir: Path, target: str, profile: str, name: str) -> Path:
	return target_dir / target / profile / name


def elf_label(elf: Path) -> str:
	"""
	>>> elf_label(elf_path(HARNESS / "features" / "none", GATE_TARGET, "release-s", "feature-struct-n1"))
	'features/none/thumbv7m-none-eabi/release-s/feature-struct-n1'
	"""
	return elf.relative_to(HARNESS).as_posix()


def swept(backends: tuple[Backend, ...], targets: tuple[str, ...]) -> tuple[Path, ...]:
	"""
	>>> [len(swept((CBOR_STATIC, BACKENDS["postcard"]), (target,))) for target in SWEPT]
	[48, 24]
	"""
	return tuple(swept_elf(*cell) for cell in cells(backends, targets))


def swept_built(backends: tuple[Backend, ...], targets: tuple[str, ...]) -> tuple[Path, ...]:
	"""What `swept` lists, built first."""
	return tuple(built(*cell) for cell in cells(backends, targets))


def cells(
	backends: tuple[Backend, ...], targets: tuple[str, ...]
) -> Iterator[tuple[Backend, str, str, str, int]]:
	return (
		(backend, shape, target, profile, count)
		for target in targets
		for backend in backends
		if backend.name in SWEPT[target]
		for shape in SHAPES
		for profile in PROFILES
		for count in COUNTS
	)


def swept_elf(backend: Backend, shape: str, target: str, profile: str, count: int) -> Path:
	return elf_path(
		target_dir(backend.name, shape, target), target, profile, crate_name(shape, backend, count)
	)


def refuse_missing(elfs: tuple[Path, ...], built_by: str) -> tuple[Path, ...]:
	"""
	>>> refuse_missing((ROOT / "Cargo.toml",), "harness.sweep") == (ROOT / "Cargo.toml",)
	True
	>>> refuse_missing((ROOT / "Cargo.toml", HARNESS / "features" / "no-such-elf"), "harness.sweep")
	Traceback (most recent call last):
	SystemExit: 1 of the 2 ELFs to read are missing, such as features/no-such-elf: build them with `camas harness.sweep`

	Raises:
		SystemExit: a declared ELF was never built.
	"""
	if missing := tuple(elf for elf in elfs if not elf.is_file()):
		raise SystemExit(
			f"{len(missing)} of the {len(elfs)} ELFs to read are missing, such as {elf_label(missing[0])}: "
			f"build them with `camas {built_by}`"
		)
	return elfs


def target_dir(backend: str, shape: str, target: str) -> Path:
	"""One cargo target dir per sweep cell, so cells build in parallel and stay incremental."""
	return HARNESS / target / f"{backend}-{shape}"
