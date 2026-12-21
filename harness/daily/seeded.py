"""A camas task run and reported, on a fresh seed if it takes one, which the report names so a failure
reproduces locally.
"""

import os
import secrets
import subprocess
from typing import TYPE_CHECKING, Final

from harness.daily.report import REPORT, SUMMARY, Report, Result, Tally, to_step_summary

if TYPE_CHECKING:
	from collections.abc import Mapping
	from pathlib import Path

TAIL_LINES: Final = 120
LOG: Final = "output.log"
TALLY: Final = "tally.json"
TALLY_VARIABLE: Final = "DAILY_TALLY"


def seeded(axis: str, task: str, out: Path, seed: int | None) -> int:
	drawn = secrets.randbits(64) if seed is None else seed
	print(f"{axis}={drawn}", flush=True)
	return reported(task, ((axis, str(drawn)),), out)


def reported(task: str, parameters: tuple[tuple[str, str], ...], out: Path) -> int:
	directory = out / task
	directory.mkdir(parents=True, exist_ok=True)
	(directory / TALLY).unlink(missing_ok=True)
	returncode = run(
		("camas", task, *flags(parameters), "--effects=(Status(),)"),
		directory / LOG,
		{**os.environ, TALLY_VARIABLE: str(directory / TALLY)},
	)
	written = report(task, parameters, returncode, (directory / LOG).read_text(errors="replace"))._replace(
		counts=counted(directory / TALLY)
	)
	(directory / REPORT).write_text(written.dumps())
	(directory / SUMMARY).write_text(written.markdown())
	to_step_summary(written.markdown())
	return returncode


def counted(tally: Path) -> Tally:
	"""
	>>> import tempfile
	>>> from pathlib import Path
	>>> with tempfile.TemporaryDirectory() as tmp:
	...     written = Path(tmp) / TALLY
	...     _ = written.write_text('{"rows": {"refused": 2, "collapsed": 0}}')
	...     counted(written), counted(Path(tmp) / "none.json")
	(Tally(rows={'refused': 2, 'collapsed': 0}), Tally(rows={}))
	"""
	return Tally.model_validate_json(tally.read_text()) if tally.is_file() else Tally(rows={})


def run(argv: tuple[str, ...], log: Path, env: Mapping[str, str]) -> int:
	r"""
	>>> import sys
	>>> import tempfile
	>>> from pathlib import Path
	>>> with tempfile.TemporaryDirectory() as tmp:
	...     log = Path(tmp) / LOG
	...     code = run((sys.executable, "-c", "print('drawn'); raise SystemExit(3)"), log, {})
	...     code, log.read_text()
	drawn
	(3, 'drawn\n')
	"""
	with (
		log.open("w", buffering=1) as written,
		subprocess.Popen(
			argv, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", env=env
		) as process,
	):
		for line in process.stdout or ():
			print(line, end="", flush=True)
			written.write(line)
	return process.returncode


def flags(parameters: tuple[tuple[str, str], ...]) -> tuple[str, ...]:
	return tuple(f"--{name}={value}" for name, value in parameters)


def report(task: str, parameters: tuple[tuple[str, str], ...], returncode: int, log: str) -> Report:
	r"""
	>>> passed = report("properties", (("SEED", "7"),), 0, "ok\n")
	>>> passed.result, passed.output, passed.reproduce
	(<Result.PASSED: 'passed'>, '', 'nix develop -c camas properties --SEED=7')
	>>> failed = report("properties", (("SEED", "7"),), 101, "".join(f"{n}\n" for n in range(TAIL_LINES + 5)))
	>>> failed.result, failed.output.splitlines()[0], len(failed.output.splitlines()) == TAIL_LINES
	(<Result.FAILED: 'failed'>, '5', True)
	>>> unseeded = report("advisories", (), 0, "")
	>>> unseeded.title, unseeded.parameters, unseeded.reproduce
	('`camas advisories`', (), 'nix develop -c camas advisories')
	"""
	invocation = " ".join(("camas", task, *flags(parameters)))
	return Report(
		title=f"`camas {task}`{' on a fresh seed' if parameters else ''}",
		result=Result.PASSED if returncode == 0 else Result.FAILED,
		parameters=parameters,
		ran=invocation,
		reproduce=f"nix develop -c {invocation}",
		output="" if returncode == 0 else "".join(log.splitlines(keepends=True)[-TAIL_LINES:]),
	)
