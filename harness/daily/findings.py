"""What a fuzz run found: every input libFuzzer wrote, summarized by what replaying it panicked
with, and grouped into classes so that many inputs of a known class don't hide a new one.
"""

import re
from itertools import groupby
from typing import Final
lazy from collections.abc import Iterable
lazy from pathlib import Path

from pydantic import BaseModel, ConfigDict, TypeAdapter

SHOWN_BYTES: Final = 512
PANIC: Final = re.compile(r"panicked at (\S+?):\n(.*)")
SANITIZER: Final = re.compile(r"==\d+== ?ERROR: (\w+): (.*)")
BYTE_LIST: Final = re.compile(r"\[(?:[0-9a-f]{2}(?:, )?)+\]")
NUMBER: Final = re.compile(r"\b(?:0x[0-9a-f]+|\d+)\b")
NUMBERED_TYPE: Final = re.compile(r"(::[A-Za-z_]+)\d+\b")


class Summary(BaseModel):
	"""Where an input failed and how: a panic's location and its message's first line, or what
	libFuzzer or the replay reported instead.
	"""

	model_config = ConfigDict(extra="forbid", frozen=True)
	at: str
	message: str

	def __str__(self) -> str:
		return f"{self.at}: {self.message}"

	@property
	def category(self) -> str:
		"""
		>>> Summary(at="src/a.rs:5:9", message="flat::Msg12<'_>: InvalidUtf8 at 40, then at 7").category
		"src/a.rs:5:9: flat::MsgN<'_>: InvalidUtf8 at N, then at N"
		>>> Summary(at="AddressSanitizer", message="stack-overflow on address 0x7ffd3a2c at pc 0x55d4e").category
		'AddressSanitizer: stack-overflow on address N at pc N'
		"""
		return f"{self.at}: {NUMBER.sub('N', NUMBERED_TYPE.sub(r'\1N', self.message))}"


class Finding(BaseModel):
	"""One input libFuzzer wrote: its file's name and length, its leading bytes in hex, and its summary."""

	model_config = ConfigDict(extra="forbid", frozen=True)
	name: str
	size: int
	hex: str
	summary: Summary

	@classmethod
	def of(cls, path: Path, summary: Summary) -> Finding:
		"""
		>>> import tempfile
		>>> from pathlib import Path
		>>> with tempfile.TemporaryDirectory() as tmp:
		...     _ = (Path(tmp) / "crash-0a").write_bytes(bytes(SHOWN_BYTES + 1))
		...     found = Finding.of(Path(tmp) / "crash-0a", Summary(at="a", message="b"))
		>>> found.name, found.size, len(found.hex) == 2 * SHOWN_BYTES
		('crash-0a', 513, True)
		"""
		contents = path.read_bytes()
		return cls(name=path.name, size=len(contents), hex=contents[:SHOWN_BYTES].hex(), summary=summary)

	@property
	def shown(self) -> str:
		"""
		>>> Finding(name="crash-0a", size=2, hex="8201", summary=Summary(at="a", message="b")).shown
		'crash-0a, 2 bytes: 8201'
		>>> Finding(name="crash-0b", size=SHOWN_BYTES + 1, hex="00", summary=Summary(at="a", message="b")).shown
		'crash-0b, 513 bytes: 00 …'
		"""
		return f"{self.name}, {self.size} bytes: {self.hex}{self.cut}"

	@property
	def cut(self) -> str:
		return " …" if self.size > SHOWN_BYTES else ""


FINDINGS: Final = TypeAdapter(tuple[Finding, ...])


def summarized(log: str) -> Summary:
	r"""What a replay's log says failed: the first panic, else the sanitizer's error, with any byte
	list in the message elided, since the finding's hex already holds the input.

	>>> print(summarized("thread 'x' panicked at src/serde_layer.rs:59:38:\nMsg0: refuses [a6, 65] as A\n  left: A\n"))
	src/serde_layer.rs:59:38: Msg0: refuses […] as A
	>>> print(summarized("==7== ERROR: libFuzzer: deadly signal\n"))
	libFuzzer: deadly signal
	>>> print(summarized("error: could not compile\n"))
	replay: no panic or sanitizer error in its output
	"""
	match PANIC.search(log), SANITIZER.search(log):
		case re.Match() as panic, _:
			return Summary(at=panic[1], message=BYTE_LIST.sub("[…]", panic[2]))
		case None, re.Match() as error:
			return Summary(at=error[1], message=error[2])
		case _:
			return Summary(at="replay", message="no panic or sanitizer error in its output")


def classes(findings: Iterable[Finding]) -> tuple[tuple[str, tuple[Finding, ...]], ...]:
	"""Each class of findings with its members, the largest class first.

	>>> found = [
	...     Finding(name=f"crash-{n}", size=1, hex="00", summary=Summary(at="a.rs:1:1", message=f"both::Msg{n}"))
	...     for n in range(3)
	... ] + [Finding(name="oom-0", size=1, hex="00", summary=Summary(at="libFuzzer", message="out-of-memory"))]
	>>> [(category, [member.name for member in members]) for category, members in classes(found)]
	[('a.rs:1:1: both::MsgN', ['crash-0', 'crash-1', 'crash-2']), ('libFuzzer: out-of-memory', ['oom-0'])]
	"""
	return tuple(
		sorted(
			(
				(category, tuple(members))
				for category, members in groupby(
					sorted(findings, key=lambda finding: finding.summary.category),
					key=lambda finding: finding.summary.category,
				)
			),
			key=lambda grouped: -len(grouped[1]),
		)
	)
