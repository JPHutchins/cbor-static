"""A fuzz target fuzzed for a while from its seeds and the corpus earlier runs grew, reported with
any input that crashed it.
"""

import os
import re
import signal
import subprocess
import time
from dataclasses import dataclass
from typing import TYPE_CHECKING, Annotated, Final
lazy from pathlib import Path

from cyclopts import Parameter, validators
from pydantic import BaseModel, ConfigDict

from harness.daily.findings import Finding, Summary, classes, summarized
from harness.daily.report import REPORT, SUMMARY, Report, Result, to_step_summary
from harness.daily.seeded import LOG, TAIL_LINES, run
from harness.workspace import FUZZ_CORPORA, ROOT, Build

if TYPE_CHECKING:
	from collections.abc import Mapping

JOB: Final = "daily_fuzz"
REPLAYED: Final = ("crash-", "leak-")
UNREPLAYED: Final = (("timeout-", "timeout"), ("oom-", "out-of-memory"), ("slow-unit-", "slow unit"))
FINDINGS: Final = (*REPLAYED, *(prefix for prefix, _ in UNREPLAYED))
REPLAYED_AT_MOST: Final = 64
REPLAY_SECONDS: Final = 120
REPLAY_BUDGET: Final = 600
STATUS: Final = "--effects=(Status(output_mode='all'),)"
PROGRESS: Final = re.compile(r"(#\d+: cov: \d+.*)$", re.MULTILINE)


@dataclass(frozen=True)
class Fuzzing:
	target: Annotated[str, Parameter(help="one of fuzz/Cargo.toml's [[bin]] names")]
	seconds: Annotated[int, Parameter(help="how long libFuzzer fuzzes", validator=validators.Number(gt=0))]
	fork: Annotated[
		int, Parameter(help="libFuzzer's -fork: worker processes", validator=validators.Number(gt=0))
	]
	build: Annotated[Build, Parameter(help="cbor-static as built by default, or with lean-errors")] = (
		Build.DEFAULT
	)

	@property
	def invocation(self) -> str:
		"""
		>>> Fuzzing("oracle", 900, 4).invocation
		'camas fuzz.fuzz --TARGET=oracle --SECONDS=900 --FORK=4'
		>>> Fuzzing("direct", 900, 4, Build.LEAN).invocation
		'camas fuzz.fuzz_lean --TARGET=direct --SECONDS=900 --FORK=4'
		"""
		return f"camas fuzz.fuzz{self.build.suffix} --TARGET={self.target} --SECONDS={self.seconds} --FORK={self.fork}"


class Axes(BaseModel):
	"""camas's `--github-matrix=axes` for `daily_fuzz` or `daily_fuzz_lean`."""

	model_config = ConfigDict(extra="forbid", frozen=True)
	TARGET: tuple[str, ...]


class Cell(BaseModel):
	"""One fuzz job of the daily workflow: its target, the camas task that runs it, the name it
	reports and uploads under, and the corpus it carries in the Actions cache.
	"""

	model_config = ConfigDict(extra="forbid", frozen=True)
	TARGET: str
	task: str
	job: str
	corpus: str


class Matrix(BaseModel):
	model_config = ConfigDict(extra="forbid", frozen=True)
	include: tuple[Cell, ...]

	@classmethod
	def of(cls, axes: Mapping[Build, Axes]) -> Matrix:
		"""
		>>> cells = Matrix.of({Build.DEFAULT: Axes(TARGET=("oracle",)), Build.LEAN: Axes(TARGET=("direct",))})
		>>> for cell in cells.include:
		...     print(cell)
		TARGET='oracle' task='daily_fuzz' job='daily_fuzz-oracle' corpus='target/fuzz/corpus/oracle'
		TARGET='direct' task='daily_fuzz_lean' job='daily_fuzz_lean-direct' corpus='target/fuzz-lean/corpus/direct'
		"""
		return cls(
			include=tuple(
				Cell(
					TARGET=target,
					task=f"{JOB}{build.suffix}",
					job=job(target, build),
					corpus=str((Path(FUZZ_CORPORA[build]) / target).relative_to(ROOT)),
				)
				for build, of_build in axes.items()
				for target in of_build.TARGET
			)
		)


def job(target: str, build: Build) -> str:
	"""
	>>> job("oracle", Build.DEFAULT), job("direct", Build.LEAN)
	('daily_fuzz-oracle', 'daily_fuzz_lean-direct')
	"""
	return f"{JOB}{build.suffix}-{target}"


def main(fuzzing: Fuzzing, out: Path) -> int:
	directory = out.resolve() / job(fuzzing.target, fuzzing.build)
	directory.mkdir(parents=True, exist_ok=True)
	for stale in found(directory / fuzzing.target):
		stale.unlink()
	returncode = run(
		(*fuzzing.invocation.split(), f"--ARTIFACTS={directory}", STATUS),
		directory / LOG,
		os.environ,
	)
	written = report(
		fuzzing,
		returncode,
		(directory / LOG).read_text(errors="replace"),
		replayed(fuzzing.target, fuzzing.build, found(directory / fuzzing.target)),
		sum(1 for _ in (Path(FUZZ_CORPORA[fuzzing.build]) / fuzzing.target).glob("*")),
	)
	(directory / REPORT).write_text(written.dumps())
	(directory / SUMMARY).write_text(written.markdown())
	to_step_summary(written.markdown())
	return returncode or int(written.result is Result.FAILED)


def found(directory: Path) -> tuple[Path, ...]:
	"""The inputs libFuzzer wrote to `directory`, if it wrote any: crashes, leaks, timeouts, OOMs and
	slow units.
	"""
	return tuple(
		sorted(path for path in directory.iterdir() if path.name.startswith(FINDINGS))
		if directory.is_dir()
		else ()
	)


def replayed(target: str, build: Build, paths: tuple[Path, ...]) -> tuple[Finding, ...]:
	r"""Each input with its summary: crashes and leaks replayed, the first `REPLAYED_AT_MOST` of them
	within `REPLAY_BUDGET` seconds in all, and timeouts, OOMs and slow units by their kind alone, as
	replaying one would take as long again.

	>>> import tempfile
	>>> from pathlib import Path
	>>> with tempfile.TemporaryDirectory() as tmp:
	...     _ = (Path(tmp) / "oom-0a").write_bytes(b"\x00")
	...     print(replayed("oracle", Build.DEFAULT, (Path(tmp) / "oom-0a",))[0].summary)
	libFuzzer: out-of-memory
	"""
	deadline = time.monotonic() + REPLAY_BUDGET
	return tuple(
		Finding.of(path, summary(target, build, path, at, deadline))
		for at, path in enumerate(sorted(paths, key=lambda path: not path.name.startswith(REPLAYED)))
	)


def summary(target: str, build: Build, path: Path, at: int, deadline: float) -> Summary:
	left = deadline - time.monotonic()
	match next((kind for prefix, kind in UNREPLAYED if path.name.startswith(prefix)), None):
		case str(kind):
			return Summary(at="libFuzzer", message=kind)
		case None if at >= REPLAYED_AT_MOST:
			return Summary(at="replay", message=f"not replayed: past the first {REPLAYED_AT_MOST}")
		case None if left <= 0:
			return Summary(at="replay", message=f"not replayed: past {REPLAY_BUDGET} s of replays")
		case None:
			return replay(target, build, path, min(REPLAY_SECONDS, left))


def replay(target: str, build: Build, path: Path, seconds: float) -> Summary:
	"""The input's summary from `fuzz.reproduce`, the command the report names to reproduce it. A
	replay past `seconds` is killed with every process it started.
	"""
	with subprocess.Popen(
		("camas", f"fuzz.reproduce{build.suffix}", f"--TARGET={target}", f"--INPUT={path}", STATUS),
		stdout=subprocess.PIPE,
		stderr=subprocess.STDOUT,
		text=True,
		errors="replace",
		start_new_session=True,
	) as process:
		try:
			return summarized(process.communicate(timeout=seconds)[0])
		except subprocess.TimeoutExpired:
			os.killpg(process.pid, signal.SIGKILL)
			process.communicate()
			return Summary(at="replay", message=f"timed out after {seconds:.0f} s")


def report(fuzzing: Fuzzing, returncode: int, log: str, findings: tuple[Finding, ...], corpus: int) -> Report:
	r"""
	>>> import tempfile
	>>> from pathlib import Path
	>>> log = (
	...     "#2 INITED cov: 5 ft: 5 corp: 1/1b\n[12:00] · [cargo fuzz run] #9: cov: 7 ft: 9 corp: 3 exec/s: 4 time: 1s\n"
	...     "[12:01] · [cargo fuzz cmin] #212\tDONE   cov: 8 ft: 9 exec/s: 0 rss: 1Mb\n"
	... )
	>>> clean = report(Fuzzing("oracle", 900, 4), 0, log, (), 12)
	>>> clean.result, clean.parameters[-1], clean.output
	(<Result.PASSED: 'passed'>, ('progress', '#9: cov: 7 ft: 9 corp: 3 exec/s: 4 time: 1s'), '')
	>>> clean.reproduce
	'nix develop -c camas fuzz.fuzz --TARGET=oracle --SECONDS=900 --FORK=4'
	>>> panic = Summary(at="src/a.rs:1:1", message="both::Msg0 refused")
	>>> crashes = tuple(
	...     Finding(name=f"crash-0{n}", size=2, hex="8201", summary=panic) for n in range(2)
	... ) + (Finding(name="oom-0c", size=1, hex="00", summary=Summary(at="libFuzzer", message="out-of-memory")),)
	>>> crashed = report(Fuzzing("oracle", 900, 4), 0, log, crashes, 12)
	>>> crashed.result, crashed.reproduce, crashed.findings == crashes
	(<Result.FAILED: 'failed'>, 'nix develop -c camas fuzz.reproduce --TARGET=oracle --INPUT="$PWD/crash-00"', True)
	>>> lean = report(Fuzzing("direct", 900, 4, Build.LEAN), 0, log, crashes, 12)
	>>> lean.title, lean.reproduce
	('`cargo fuzz` on direct for 900 s, built with lean-errors', 'nix develop -c camas fuzz.reproduce_lean --TARGET=direct --INPUT="$PWD/crash-00"')
	>>> print(crashed.output.removeprefix(log))
	<BLANKLINE>
	2 x src/a.rs:1:1: both::MsgN refused
	crash-00, 2 bytes: 8201
	<BLANKLINE>
	1 x libFuzzer: out-of-memory
	oom-0c, 1 bytes: 00
	<BLANKLINE>
	>>> report(Fuzzing("oracle", 900, 4), 1, "error: could not compile", (), 0).parameters[-1]
	('progress', 'none')
	"""
	return Report(
		title=f"`cargo fuzz` on {fuzzing.target} for {fuzzing.seconds} s{title(fuzzing.build)}",
		result=Result.PASSED if returncode == 0 and not findings else Result.FAILED,
		parameters=(
			("TARGET", fuzzing.target),
			("seconds", str(fuzzing.seconds)),
			("fork", str(fuzzing.fork)),
			("build", fuzzing.build.value),
			("corpus", str(corpus)),
			("progress", (PROGRESS.findall(log) or ["none"])[-1]),
		),
		ran=fuzzing.invocation,
		reproduce=(
			f'nix develop -c camas fuzz.reproduce{fuzzing.build.suffix} --TARGET={fuzzing.target} --INPUT="$PWD/{findings[0].name}"'
			if findings
			else f"nix develop -c {fuzzing.invocation}"
		),
		output=""
		if returncode == 0 and not findings
		else "".join(log.splitlines(keepends=True)[-TAIL_LINES:])
		+ "".join(
			f"\n{len(members)} x {category}\n{members[0].shown}\n" for category, members in classes(findings)
		),
		findings=findings,
	)


def title(build: Build) -> str:
	"""
	>>> title(Build.DEFAULT), title(Build.LEAN)
	('', ', built with lean-errors')
	"""
	match build:
		case Build.DEFAULT:
			return ""
		case Build.LEAN:
			return ", built with lean-errors"
