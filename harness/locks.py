"""Cargo's lock files: the workspace's, which every generated crate starts from, and the crates' own."""

import tomllib
from functools import cache
from typing import Final
lazy from pathlib import Path

from pydantic import BaseModel, ConfigDict

from harness.backends.backend import ROOT

WORKSPACE: Final = ROOT / "Cargo.lock"


class Package(BaseModel):
	model_config = ConfigDict(extra="allow", frozen=True)
	name: str
	version: str


class Lock(BaseModel):
	model_config = ConfigDict(extra="allow", frozen=True)
	package: tuple[Package, ...]

	@classmethod
	def read(cls, path: Path) -> Lock:
		return cls.model_validate(tomllib.loads(path.read_text()))

	def versions(self, crate: str) -> tuple[str, ...]:
		return tuple(sorted(package.version for package in self.package if package.name == crate))

	def version(self, crate: str) -> str:
		"""
		>>> lock = Lock(package=(Package(name="half", version="2.7.1"), Package(name="rand", version="0.8.5"),
		...     Package(name="rand", version="0.10.3")))
		>>> lock.version("half")
		'2.7.1'
		>>> lock.version("rand")
		Traceback (most recent call last):
		SystemExit: Cargo.lock holds rand at ('0.10.3', '0.8.5'), not one version
		>>> lock.version("minicbor")
		Traceback (most recent call last):
		SystemExit: Cargo.lock holds minicbor at (), not one version

		Raises:
			SystemExit: the lock holds `crate` at no version, or at more than one.
		"""
		match self.versions(crate):
			case (version,):
				return version
			case versions:
				raise SystemExit(f"Cargo.lock holds {crate} at {versions}, not one version")

	def shared(self, other: Lock) -> tuple[str, ...]:
		"""
		>>> Lock(package=(Package(name="b", version="1"), Package(name="a", version="1"))).shared(
		...     Lock(package=(Package(name="c", version="1"), Package(name="b", version="2"))))
		('b',)
		"""
		return tuple(
			sorted({package.name for package in self.package} & {package.name for package in other.package})
		)


@cache
def workspace() -> Lock:
	return Lock.read(WORKSPACE)


def drifted(pinned: Lock, generated: Lock) -> tuple[str, ...]:
	"""What `generated` holds at a version that `pinned` holds only others of. A crate may use one of
	two pinned versions, and packages that `pinned` lacks.

	>>> pinned = Lock(package=(Package(name="syn", version="2.0.119"), Package(name="syn", version="3.0.10")))
	>>> drifted(pinned, Lock(package=(Package(name="syn", version="3.0.10"), Package(name="cobs", version="0.3.0"))))
	()
	>>> drifted(pinned, Lock(package=(Package(name="syn", version="2.0.119"), Package(name="syn", version="3.0.11"))))
	("syn at 3.0.11, not one of ('2.0.119', '3.0.10')",)
	"""
	return tuple(
		f"{crate} at {version}, not one of {pinned.versions(crate)}"
		for crate in pinned.shared(generated)
		for version in generated.versions(crate)
		if version not in pinned.versions(crate)
	)
