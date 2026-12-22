import os
import subprocess
lazy from pathlib import Path

import pytest
from cyclopts import CycloptsError

from harness.daily import fuzz, issue
from harness.daily.__main__ import app
from harness.daily.comment import comment
from harness.daily.report import REPORT, SAMPLE, Report, Result
from harness.daily.seeded import LOG
from harness.workspace import Build

FUZZED = fuzz.report(fuzz.Fuzzing("oracle", 900, 4), 0, "", (), 0)


def seeded_with(seed: int) -> list[str]:
	return ["seeded", "properties", "--axis", "SEED", "--out", "out", "--seed", str(seed)]


@pytest.mark.parametrize("seed", [-1, 2**64])
def test_a_seed_outside_proptests_u64_is_rejected(seed: int) -> None:
	with pytest.raises(CycloptsError):
		app.parse_args(seeded_with(seed), exit_on_error=False, print_error=False)


@pytest.mark.parametrize("seed", [0, 2**64 - 1])
def test_a_seed_inside_proptests_u64_parses(seed: int) -> None:
	assert app.parse_args(seeded_with(seed), exit_on_error=False)[1].arguments["seed"] == seed


@pytest.mark.parametrize("outcome", [(0, Result.PASSED), (3, Result.FAILED)])
@pytest.mark.parametrize(
	("command", "parameters"),
	[(("seeded", "--axis", "SEED", "--seed", "7"), (("SEED", "7"),)), (("unseeded",), ())],
)
def test_a_task_run_reports_to_the_summary_and_passes_its_exit_code_through(
	tmp_path: Path,
	monkeypatch: pytest.MonkeyPatch,
	outcome: tuple[int, Result],
	command: tuple[str, ...],
	parameters: tuple[tuple[str, str], ...],
) -> None:
	(tmp_path / "bin").mkdir()
	(tmp_path / "bin" / "camas").write_text(f'#!/bin/sh\necho "camas $*"\nexit {outcome[0]}\n')
	(tmp_path / "bin" / "camas").chmod(0o755)
	monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
	monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(tmp_path / "summary.md"))

	code = app(
		[*command, "--task", "properties", "--out", str(tmp_path / "out")], result_action="return_value"
	)
	written = Report.loads((tmp_path / "out" / "properties" / REPORT).read_text())
	assert ((code, written.result), written.parameters) == (outcome, parameters)
	assert (tmp_path / "summary.md").read_text() == written.markdown()


@pytest.mark.parametrize("result", [Result.PASSED, Result.FAILED])
def test_the_issue_command_writes_the_verdicts_summary_without_the_task_reports(
	tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str], result: Result
) -> None:
	reported = SAMPLE._replace(result=result)
	(tmp_path / "reports" / "daily_properties" / "properties").mkdir(parents=True)
	(tmp_path / "reports" / "daily_properties" / "properties" / REPORT).write_text(reported.dumps())
	(tmp_path / "reports" / "daily_fuzz-oracle" / "daily_fuzz-oracle").mkdir(parents=True)
	(tmp_path / "reports" / "daily_fuzz-oracle" / "daily_fuzz-oracle" / REPORT).write_text(FUZZED.dumps())
	monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(tmp_path / "summary.md"))
	run = issue.Run("https://github.com/o/r", "42", "0123456789abcdef", "main")

	with pytest.raises(SystemExit) as exited:
		app(
			[
				"issue",
				"--matrix",
				'{"task": ["daily_properties"]}',
				"--fuzz-matrix",
				fuzz.Matrix.of({Build.DEFAULT: fuzz.Axes(TARGET=("oracle",))}).model_dump_json(),
				"--reports",
				str(tmp_path / "reports"),
				"--repository-url",
				run.repository_url,
				"--run-id",
				run.run_id,
				"--sha",
				run.sha,
				"--ref",
				run.ref,
				"--body",
				str(tmp_path / "issue.md"),
				"--failing-inputs",
				str(tmp_path / "failing-inputs.md"),
				"--label",
				"rolling",
			]
		)

	verdict = issue.verdict(
		(issue.Reported("daily_properties", reported), issue.Reported("daily_fuzz-oracle", FUZZED)), run
	)
	assert exited.value.code == 0
	assert (tmp_path / "summary.md").read_text() == issue.summary(verdict, "rolling")
	assert "<details>" not in (tmp_path / "summary.md").read_text()
	match verdict:
		case issue.Clean():
			assert (capsys.readouterr().out, (tmp_path / "issue.md").exists()) == ("verdict=clean\n", False)
			assert not (tmp_path / "failing-inputs.md").exists()
			assert (tmp_path / "summary.md").read_text() == "### ✅ Daily run clean\n"
		case issue.Failing(title=title, body=body, jobs=jobs):
			assert capsys.readouterr().out == f"verdict=failing\ntitle={title}\n"
			assert (tmp_path / "issue.md").read_text() == body
			assert (tmp_path / "failing-inputs.md").read_text() == comment(jobs, run)
			assert "label%3A%22rolling%22" in (tmp_path / "summary.md").read_text()
			assert "| daily_properties | ❌ failed |" in (tmp_path / "summary.md").read_text()


@pytest.mark.parametrize("build", list(Build))
@pytest.mark.parametrize(
	("code", "finding", "result"),
	[(0, None, Result.PASSED), (1, "crash-0a1b", Result.FAILED), (0, "oom-0a1b", Result.FAILED)],
)
def test_a_fuzz_run_reports_its_findings_and_fails_on_any(
	tmp_path: Path,
	monkeypatch: pytest.MonkeyPatch,
	*,
	build: Build,
	code: int,
	finding: str | None,
	result: Result,
) -> None:
	job = fuzz.job("oracle", build)
	(tmp_path / "out" / job / "oracle").mkdir(parents=True)
	(tmp_path / "out" / job / "oracle" / "crash-stale").write_bytes(b"\x00")
	(tmp_path / "bin").mkdir()
	(tmp_path / "bin" / "camas").write_text(
		"#!/bin/sh\n"
		'echo "camas $*"\n'
		f"case $1 in fuzz.reproduce{build.suffix}) printf \"thread 'x' panicked at src/a.rs:1:2:\\nMsg3 refused [82, 01]\\n\"; exit 1;; esac\n"
		+ (
			f'for arg; do case $arg in --ARTIFACTS=*) mkdir -p "${{arg#--ARTIFACTS=}}/oracle"; printf "\\202\\001" > "${{arg#--ARTIFACTS=}}/oracle/{finding}";; esac; done\n'
			if finding
			else ""
		)
		+ f"exit {code}\n"
	)
	(tmp_path / "bin" / "camas").chmod(0o755)
	monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
	monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(tmp_path / "summary.md"))

	assert fuzz.main(fuzz.Fuzzing("oracle", 60, 1, build), tmp_path / "out") == int(result is Result.FAILED)
	written = Report.loads((tmp_path / "out" / job / REPORT).read_text())
	assert f"camas fuzz.fuzz{build.suffix} --TARGET=oracle" in (tmp_path / "out" / job / LOG).read_text()
	assert written.result == result
	assert "crash-stale" not in written.output
	assert (f"{finding}, 2 bytes: 8201" in written.output) == (finding is not None)
	assert [str(found.summary) for found in written.findings] == {
		None: [],
		"crash-0a1b": ["src/a.rs:1:2: Msg3 refused […]"],
		"oom-0a1b": ["libFuzzer: out-of-memory"],
	}[finding]
	assert (tmp_path / "summary.md").read_text() == written.markdown()


def test_a_fuzz_job_without_a_report_reads_as_missing(tmp_path: Path) -> None:
	assert issue.jobs((fuzz.job("cose", Build.DEFAULT),), tmp_path) == (issue.Missing("daily_fuzz-cose"),)


@pytest.fixture
def gh(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
	"""A fake `gh api` that logs its arguments and answers with the open issues `listed.json` holds,
	or with the issue it opens.
	"""
	(tmp_path / "bin").mkdir()
	(tmp_path / "bin" / "gh").write_text(
		"#!/bin/sh\n"
		f'echo "$*" >> "{tmp_path / "calls.log"}"\n'
		f'case "$*" in *"-X GET"*) cat "{tmp_path / "listed.json"}";; *) echo \'{{"number": 9}}\';; esac\n'
	)
	(tmp_path / "bin" / "gh").chmod(0o755)
	monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
	return tmp_path


@pytest.mark.parametrize(
	("listed", "number", "writes"),
	[
		(
			'[{"number": 3, "pull_request": {}}, {"number": 5, "title": "t"}]',
			5,
			"-X PATCH repos/o/r/issues/5 -f title=T",
		),
		('[{"number": 3, "pull_request": {}}]', 9, "repos/o/r/issues -f title=T"),
	],
)
def test_a_failing_run_updates_or_opens_the_issue_and_comments_on_it(
	gh: Path, listed: str, number: int, writes: str
) -> None:
	(gh / "listed.json").write_text(listed)
	app(
		[
			"post",
			"--repository",
			"o/r",
			"--label",
			"daily",
			"--title",
			"T",
			"--body",
			"b.md",
			"--failing-inputs",
			"c.md",
		],
		result_action="return_value",
	)
	calls = (gh / "calls.log").read_text().splitlines()
	assert calls[0] == "api -X GET repos/o/r/issues -f labels=daily -f state=open"
	assert calls[1].startswith(f"api {writes}")
	assert calls[2:] == [f"api repos/o/r/issues/{number}/comments -F body=@c.md"]


def test_a_clean_run_closes_every_open_issue_but_pull_requests(gh: Path) -> None:
	(gh / "listed.json").write_text('[{"number": 3, "pull_request": {}}, {"number": 5}, {"number": 7}]')
	app(["close", "--repository", "o/r", "--label", "daily", "--run-url", "U"], result_action="return_value")
	assert (gh / "calls.log").read_text().splitlines()[1:] == [
		call
		for number in (5, 7)
		for call in (
			f"api repos/o/r/issues/{number}/comments -f body=Closed by the clean run U.",
			f"api -X PATCH repos/o/r/issues/{number} -f state=closed -f state_reason=completed",
		)
	]


@pytest.fixture
def camas(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
	"""A fake camas whose replays panic at once, or, for an input named `crash-slow`, start a
	child that outlives a short timeout.
	"""
	(tmp_path / "bin").mkdir()
	(tmp_path / "bin" / "camas").write_text(
		"#!/bin/sh\n"
		'case "$*" in *crash-slow*) sleep 60 & echo $! > "' + str(tmp_path / "child.pid") + '"; wait;; esac\n'
		"printf \"thread 'x' panicked at src/a.rs:1:2:\\nMsg3 refused\\n\"\n"
	)
	(tmp_path / "bin" / "camas").chmod(0o755)
	monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
	return tmp_path


def test_only_the_first_crashes_are_replayed(camas: Path) -> None:
	paths = (*(camas / f"crash-{n:03}" for n in range(fuzz.REPLAYED_AT_MOST + 1)), camas / "oom-0")
	for path in paths:
		path.write_bytes(b"\x00")
	summaries = [
		str(found.summary) for found in fuzz.replayed("oracle", Build.DEFAULT, tuple(reversed(paths)))
	]
	assert summaries == [
		*["src/a.rs:1:2: Msg3 refused"] * fuzz.REPLAYED_AT_MOST,
		f"replay: not replayed: past the first {fuzz.REPLAYED_AT_MOST}",
		"libFuzzer: out-of-memory",
	]


def test_a_replay_past_its_time_is_killed_with_what_it_started(camas: Path) -> None:
	(camas / "crash-slow").write_bytes(b"\x00")
	assert str(fuzz.replay("oracle", Build.DEFAULT, camas / "crash-slow", 1)) == "replay: timed out after 1 s"
	assert not running(int((camas / "child.pid").read_text()))


def test_a_process_reaped_between_the_open_and_the_read_is_not_running(
	monkeypatch: pytest.MonkeyPatch,
) -> None:
	def reaped_once_open(cmdline: Path) -> bytes:
		with cmdline.open("rb") as opened:
			process.kill()
			process.wait()
			return opened.read()

	with subprocess.Popen(("sleep", "60")) as process:
		monkeypatch.setattr(Path, "read_bytes", reaped_once_open)
		try:
			assert not running(process.pid)
		finally:
			process.kill()


def running(pid: int) -> bool:
	"""Whether `pid` is a live process: a reaped one has no /proc entry, or one that can't be read, and a
	zombie an empty cmdline.
	"""
	try:
		return bool(Path(f"/proc/{pid}/cmdline").read_bytes())
	except FileNotFoundError, ProcessLookupError:
		return False
