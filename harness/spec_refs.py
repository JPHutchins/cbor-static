"""Fail on a requirement, decision or question ID of the tracker in a source file or its path. A
reader without the tracker open learns nothing from one; a commit message is the place to cite it.
"""

import re
import subprocess
from typing import TYPE_CHECKING, Final, NamedTuple
lazy from pathlib import Path

from cyclopts import App

from harness.backends.backend import ROOT

if TYPE_CHECKING:
	from collections.abc import Iterator

SOURCES: Final = ("*.rs", "*.py", "*.yaml", "*.yml", "*.toml", "*.nix", "*.awk")
REFERENCE: Final = re.compile(
	r"""
	\bsha(?:256|512)-[A-Za-z0-9+/]+=*
	| (?<![A-Za-z0-9])
	(?P<cited>
		[Rr]-?\d{3}
		| [Dd]-\d{2}[a-z]? | D\d{2} | d0\d
		| Q-(?:\d{1,2}|[A-Z]) | Q\d{1,2}(?!\.\d)
	)
	(?![a-z0-9]|[A-Z](?![a-z]))
	""",
	re.VERBOSE,
)

app = App(help=__doc__)


class Reference(NamedTuple):
	where: str
	cited: str

	def __str__(self) -> str:
		"""
		>>> str(Reference("src/lib.rs:7", "an ID"))
		'src/lib.rs:7: an ID'
		"""
		return f"{self.where}: {self.cited}"


@app.default
def main() -> int:
	found = tuple(
		reference for path in sources(ROOT) for reference in references(path, (ROOT / path).read_text())
	)
	print(
		*found,
		"spec_refs: cite these in the commit message instead" if found else "spec_refs: none",
		sep="\n",
	)
	return int(bool(found))


def sources(root: Path) -> tuple[str, ...]:
	"""The source files under `root` that git tracks, or would once added.

	>>> "harness/spec_refs.py" in sources(ROOT), "README.md" in sources(ROOT)
	(True, False)
	"""
	return tuple(
		path
		for path in subprocess.run(
			("git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *SOURCES),
			cwd=root,
			check=True,
			stdout=subprocess.PIPE,
			text=True,
		).stdout.split("\0")
		if path and (root / path).is_file()
	)


def references(path: str, text: str) -> Iterator[Reference]:
	r"""
	>>> [reference.where for reference in references("lib.rs", f"// one\n// two (D-{11}b, Q{5})")]
	['lib.rs:2', 'lib.rs:2']
	"""
	yield from (Reference(path, cited) for cited in cited_in(path))
	yield from (
		Reference(f"{path}:{number}", cited)
		for number, line in enumerate(text.splitlines(), 1)
		for cited in cited_in(line)
	)


def cited_in(line: str) -> tuple[str, ...]:
	"""
	>>> cited_in(f"as R-{101} asks (#5 Q{19})") == (f"R-{101}", f"Q{19}"), cited_in("RFC 8949 §4.2.1")
	(True, ())
	"""
	return tuple(match["cited"] for match in REFERENCE.finditer(line) if match["cited"])


if __name__ == "__main__":
	app()
