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
	source: str | None = None

	def __str__(self) -> str:
		"""
		>>> print(Package(name="cobs", version="0.3.0", source="registry+x"), Package(name="postcard", version="1.1.3"))
		cobs at 0.3.0 from registry+x postcard at 1.1.3
		"""
		return f"{self.name} at {self.version}" + (f" from {self.source}" if self.source else "")


class Lock(BaseModel):
	model_config = ConfigDict(extra="allow", frozen=True)
	package: tuple[Package, ...]

	@classmethod
	def read(cls, path: Path) -> Lock:
		return cls.model_validate(tomllib.loads(path.read_text()))

	def named(self, crate: str) -> tuple[Package, ...]:
		return tuple(package for package in self.package if package.name == crate)

	def versions(self, crate: str) -> tuple[str, ...]:
		return tuple(sorted(package.version for package in self.named(crate)))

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
	"""What `generated` holds and `pinned` doesn't. A crate may use either of two pinned versions. A
	package without a source is one that a path names: `pinned` may lack it, or hold its version from a source.

	>>> pinned = Lock(package=(Package(name="syn", version="2.0.119", source="registry+x"), Package(name="syn", version="3.0.10", source="registry+x")))
	>>> drifted(pinned, Lock(package=(Package(name="syn", version="3.0.10", source="registry+x"), Package(name="syn", version="2.0.119"), Package(name="postcard", version="1.1.3"))))
	()
	>>> drifted(pinned, Lock(package=(Package(name="syn", version="2.0.119", source="registry+x"), Package(name="syn", version="3.0.11", source="registry+x"))))
	("syn at 3.0.11 from registry+x, not one of ('syn at 2.0.119 from registry+x', 'syn at 3.0.10 from registry+x')",)
	>>> drifted(pinned, Lock(package=(Package(name="syn", version="3.0.10", source="git+x"),)))
	("syn at 3.0.10 from git+x, not one of ('syn at 2.0.119 from registry+x', 'syn at 3.0.10 from registry+x')",)
	>>> drifted(pinned, Lock(package=(Package(name="cobs", version="0.3.0", source="registry+x"),)))
	("cobs at 0.3.0 from registry+x, which the workspace's lacks: pin it in cbor-static-conformance/Cargo.toml",)
	"""
	return tuple(
		f"{package}, not one of {tuple(map(str, held))}"
		if held
		else f"{package}, which the workspace's lacks: pin it in cbor-static-conformance/Cargo.toml"
		for package in generated.package
		for held in (pinned.named(package.name),)
		if (held or package.source)
		and not any(
			(pin.version, pin.source) == (package.version, package.source or pin.source) for pin in held
		)
	)
