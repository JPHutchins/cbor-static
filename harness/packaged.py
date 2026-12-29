"""Fail if a published crate packs a file that REUSE.toml licenses differently from the crate."""

import subprocess
import sys
import tomllib
from typing import TYPE_CHECKING, Final

from cyclopts import App
from pydantic import BaseModel, ConfigDict, Field

from harness.backends.backend import ROOT

if TYPE_CHECKING:
	from collections.abc import Iterable

PUBLISHED: Final = ("cbor-static", "cbor-static-codegen", "cbor-static-derive")
EVERY_FILE: Final = "**"

app = App(help=__doc__)


class Annotation(BaseModel):
	model_config = ConfigDict(extra="ignore", frozen=True)
	path: str | tuple[str, ...]
	license: str = Field(alias="SPDX-License-Identifier")


class Reuse(BaseModel):
	model_config = ConfigDict(extra="ignore", frozen=True)
	annotations: tuple[Annotation, ...]


@app.default
def main() -> int:
	problems = (
		*stale(annotations(), tracked()),
		*foreign(annotations(), (f"{crate}/{name}" for crate in PUBLISHED for name in packed(crate))),
	)
	print("\n".join(problems) or "packaged: every packed file has its crate's license")
	return int(bool(problems))


def annotations() -> tuple[Annotation, ...]:
	return Reuse.model_validate(tomllib.loads((ROOT / "REUSE.toml").read_text())).annotations


def stale(annotated: tuple[Annotation, ...], files: frozenset[str]) -> tuple[str, ...]:
	"""
	>>> stale((Annotation.model_validate({"path": "a.rs", "SPDX-License-Identifier": "MIT"}),), frozenset({"b.rs"}))
	('packaged: REUSE.toml annotates a.rs, which is not a tracked file',)
	"""
	return tuple(
		f"packaged: REUSE.toml annotates {path}, which is not a tracked file"
		for path in overrides(annotated)
		if path not in files
	)


def foreign(annotated: tuple[Annotation, ...], files: Iterable[str]) -> tuple[str, ...]:
	"""
	>>> foreign((Annotation.model_validate({"path": "a.rs", "SPDX-License-Identifier": "0BSD"}),), ("a.rs", "b.rs"))
	('packaged: a.rs is packed, but REUSE.toml licenses it as 0BSD',)
	"""
	return tuple(
		f"packaged: {name} is packed, but REUSE.toml licenses it as {overrides(annotated)[name]}"
		for name in files
		if name in overrides(annotated)
	)


def overrides(annotated: tuple[Annotation, ...]) -> dict[str, str]:
	"""
	>>> overrides((Annotation.model_validate({"path": ["a.rs", "b.rs"], "SPDX-License-Identifier": "0BSD"}),))
	{'a.rs': '0BSD', 'b.rs': '0BSD'}
	"""
	return {
		path: annotation.license
		for annotation in annotated
		for path in ((annotation.path,) if isinstance(annotation.path, str) else annotation.path)
		if path != EVERY_FILE
	}


def tracked() -> frozenset[str]:
	return frozenset(listed("git", "ls-files"))


def packed(crate: str) -> tuple[str, ...]:
	return listed("cargo", "package", "--list", "--allow-dirty", "--package", crate)


def listed(*argv: str) -> tuple[str, ...]:
	return tuple(
		subprocess.run(argv, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout.splitlines()
	)


if __name__ == "__main__":
	sys.exit(app())
