from typing import Annotated
lazy from pathlib import Path

from cyclopts import App, Parameter, validators

import harness.daily.fuzz
import harness.daily.post
import harness.daily.seeded
from harness.daily import issue
from harness.daily.comment import comment
from harness.daily.findings import Finding, Summary
from harness.daily.report import SAMPLE, Result, to_step_summary
from harness.workspace import Build

app = App()


@app.command
def seeded(
	task: str,
	axis: Annotated[str, Parameter(help="the task's matrix axis that carries the seed")],
	out: Path,
	seed: Annotated[
		int | None,
		Parameter(help="reuse a seed instead of drawing one", validator=validators.Number(gte=0, lt=2**64)),
	] = None,
) -> int:
	"""Run a camas task on a fresh seed and report it."""
	return harness.daily.seeded.seeded(axis, task, out, seed)


@app.command
def unseeded(task: str, out: Path) -> int:
	"""Run a camas task that takes no seed and report it."""
	return harness.daily.seeded.reported(task, (), out)


@app.command
def fuzz(
	fuzzing: Annotated[harness.daily.fuzz.Fuzzing, Parameter(name="*")],
	out: Annotated[Path, Parameter(help="where the job's directory, with its report and crash inputs, goes")],
) -> int:
	"""Fuzz one target from its seeds and its grown corpus, and report it with any crash input."""
	return harness.daily.fuzz.main(fuzzing, out)


@app.command(name="fuzz-matrix")
def fuzz_matrix(
	axes: Annotated[str, Parameter(help="camas daily_fuzz --github-matrix=axes, as JSON")],
	lean_axes: Annotated[str, Parameter(help="camas daily_fuzz_lean --github-matrix=axes, as JSON")],
) -> int:
	"""The fuzz jobs' include matrix: each target with its task, job name and corpus path."""
	print(
		harness.daily.fuzz.Matrix.of(
			{
				Build.DEFAULT: harness.daily.fuzz.Axes.model_validate_json(axes),
				Build.LEAN: harness.daily.fuzz.Axes.model_validate_json(lean_axes),
			}
		).model_dump_json()
	)
	return 0


@app.command(name="issue")
def rolling(
	matrices: Annotated[issue.Matrices, Parameter(name="*")],
	reports: Annotated[Path, Parameter(help="the downloaded artifacts, one directory per task")],
	run: Annotated[issue.Run, Parameter(name="*")],
	written: Annotated[issue.Written, Parameter(name="*")],
	label: Annotated[
		str, Parameter(help="the rolling issue's label, which the job summary's issue link searches")
	],
) -> int:
	"""The rolling issue's verdict, as GITHUB_OUTPUT lines and a job summary."""
	verdict = issue.verdict(
		issue.jobs(
			(
				*issue.Tasks.model_validate_json(matrices.matrix).task,
				*(
					cell.job
					for cell in harness.daily.fuzz.Matrix.model_validate_json(matrices.fuzz_matrix).include
				),
			),
			reports,
		),
		run,
	)
	to_step_summary(issue.summary(verdict, label))
	match verdict:
		case issue.Clean():
			print("verdict=clean")
		case issue.Failing(title=title, body=text, jobs=jobs, run=failed):
			written.body.write_text(text)
			written.failing_inputs.write_text(comment(jobs, failed))
			print(f"verdict=failing\ntitle={title}")
	return 0


@app.command
def post(
	repository: Annotated[str, Parameter(help="owner/name")],
	label: Annotated[str, Parameter(help="the label that finds the rolling issue")],
	title: Annotated[str, Parameter(help="the title `issue` gave a failing verdict")],
	body: Annotated[Path, Parameter(help="the body `issue` wrote")],
	failing_inputs: Annotated[Path, Parameter(help="the failing inputs' comment `issue` wrote")],
) -> int:
	"""Update the rolling issue, or open it, and comment a failing run's inputs on it."""
	print(f"issue #{harness.daily.post.failing(repository, label, title, body, failing_inputs)}")
	return 0


@app.command
def close(
	repository: Annotated[str, Parameter(help="owner/name")],
	label: Annotated[str, Parameter(help="the label that finds the rolling issue")],
	run_url: Annotated[str, Parameter(help="the clean run, which the closing comment names")],
) -> int:
	"""Close every open rolling issue after a clean run."""
	print(f"closed {harness.daily.post.clean(repository, label, run_url)}")
	return 0


@app.command
def render(
	label: Annotated[str, Parameter(help="the label the sample's issue link searches")] = "sample",
) -> int:
	"""A dry run: a sample job summary, report job summaries, issue body and failing inputs' comment.

	Raises:
		AssertionError: the sample reads as clean.
	"""
	match issue.verdict(
		(
			issue.Reported("daily_properties", SAMPLE),
			issue.Reported("daily_other", SAMPLE._replace(result=Result.PASSED, output="")),
			issue.Missing("daily_missing"),
			issue.Reported(
				"daily_fuzz-serde",
				SAMPLE._replace(
					findings=(
						*(
							Finding(
								name=f"crash-{n}",
								size=2,
								hex="a1bf",
								summary=Summary(
									at="src/serde_layer.rs:59:38",
									message=f"flat::both::Msg{n}: the layers refuse apart",
								),
							)
							for n in range(2)
						),
						Finding(
							name="oom-2",
							size=1,
							hex="00",
							summary=Summary(at="libFuzzer", message="out-of-memory"),
						),
					)
				),
			),
		),
		issue.Run("https://github.com/JPHutchins/cbor-static", "1", "0123456789abcdef", "main"),
	):
		case issue.Failing() as failing:
			print(
				f"# Job summary\n\n{SAMPLE.markdown()}\n"
				f"# Report job summary, failing\n\n{issue.summary(failing, label)}\n"
				f"# Report job summary, clean\n\n{issue.summary(issue.Clean(), label)}\n"
				f"# Issue: {failing.title}\n\n{failing.body}\n"
				f"# Failing inputs' comment\n\n{comment(failing.jobs, failing.run)}"
			)
		case issue.Clean():
			raise AssertionError("a sample with a failing job reads as clean")
	return 0


if __name__ == "__main__":
	app()
