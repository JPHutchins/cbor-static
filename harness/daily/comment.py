"""The comment each failing daily run leaves on the rolling issue, so failing inputs accumulate where
the issue's body keeps only the latest run: every failing job, and every input a fuzz job found, in
hex, grouped by class.
"""

from html import escape
from itertools import accumulate, takewhile
from typing import TYPE_CHECKING, Final

from harness import markdown
from harness.daily.findings import classes
from harness.daily.issue import BODY_LIMIT, Missing, Reported, Run, Unreadable, passed
from harness.daily.report import code, fence
from harness.markdown import Column

if TYPE_CHECKING:
	from harness.daily.findings import Finding
	from harness.daily.issue import Job

SEEDED_OUTPUT: Final = 6000
UNSHOWN_NAMES: Final = 4000

type Shown = frozenset[tuple[str, str]]


def comment(jobs: tuple[Job, ...], run: Run) -> str:
	"""As many inputs' hex as fit under the issue's size limit, in class order; the rest by name.

	>>> from harness.daily.findings import Finding, Summary
	>>> from harness.daily.report import SAMPLE
	>>> RUN = Run("https://github.com/o/r", "42", "0123456789abcdef", "main")
	>>> found = tuple(
	...     Finding(name=f"crash-{n}", size=2, hex="8201", summary=Summary(at="a.rs:1:1", message=f"both::Msg{n}: refused"))
	...     for n in range(2)
	... )
	>>> fuzzed = Reported("daily_fuzz-serde", SAMPLE._replace(findings=found))
	>>> print(comment((fuzzed, Missing("daily_fuzz-cose")), RUN))
	Daily run [42](https://github.com/o/r/actions/runs/42) on `main` at [`0123456`](https://github.com/o/r/commit/0123456789abcdef) failed. Its failing inputs:
	<BLANKLINE>
	### daily_fuzz-serde: 2 inputs in 1 class
	<BLANKLINE>
	| inputs | class |
	|---|---|
	| 2 | `a.rs:1:1: both::MsgN: refused` |
	<BLANKLINE>
	<details><summary>2 x <code>a.rs:1:1: both::MsgN: refused</code></summary>
	<BLANKLINE>
	`crash-0`, 2 bytes: `a.rs:1:1: both::Msg0: refused`
	```text
	8201
	```
	<BLANKLINE>
	`crash-1`, 2 bytes: `a.rs:1:1: both::Msg1: refused`
	```text
	8201
	```
	<BLANKLINE>
	</details>
	<BLANKLINE>
	### daily_fuzz-cose: no report
	<BLANKLINE>
	The job's log is in the run.
	<BLANKLINE>
	<BLANKLINE>
	>>> huge = tuple(
	...     Finding(name=f"crash-x{n}", size=20000, hex="00" * 20000, summary=Summary(at="a", message="<b>"))
	...     for n in range(3)
	... )
	>>> cut = comment((Reported("daily_fuzz-serde", SAMPLE._replace(findings=huge)),), RUN)
	>>> len(cut) <= BODY_LIMIT, cut.count("```text"), "<code>a: &lt;b&gt;</code>" in cut
	(True, 1, True)
	>>> print(cut.splitlines()[-1])
	2 inputs not shown here: crash-x1, crash-x2. Their files are in [the run's artifacts](https://github.com/o/r/actions/runs/42#artifacts).
	"""
	return capped(rendered(jobs, run, fitting(jobs, run)), run)


def fitting(jobs: tuple[Job, ...], run: Run) -> Shown:
	"""The longest run of inputs, in the comment's order, whose hex fits beside everything else."""
	inputs = tuple(
		(job.task, finding)
		for job in jobs
		if isinstance(job, Reported) and not passed(job)
		for _, members in classes(job.report.findings)
		for finding in members
	)
	room = BODY_LIMIT - len(rendered(jobs, run, frozenset()))
	return frozenset(
		(task, finding.name)
		for (task, finding), _ in takewhile(
			lambda shown: shown[1] <= room,
			zip(inputs, accumulate(len(block(finding)) for _, finding in inputs), strict=True),
		)
	)


def rendered(jobs: tuple[Job, ...], run: Run, shown: Shown) -> str:
	unshown = tuple(
		finding.name
		for job in jobs
		if isinstance(job, Reported) and not passed(job)
		for finding in job.report.findings
		if (job.task, finding.name) not in shown
	)
	return (
		f"Daily run [{run.run_id}]({run.url}) on {code(run.ref)} at [`{run.sha[:7]}`]"
		f"({run.repository_url}/commit/{run.sha}) failed. Its failing inputs:\n\n"
		+ "".join(section(job, shown) for job in jobs if not passed(job))
		+ (
			""
			if not unshown
			else f"{len(unshown)} input{'s' if len(unshown) > 1 else ''} not shown here: "
			f"{', '.join(unshown)[:UNSHOWN_NAMES]}. Their files are in [the run's artifacts]({run.url}#artifacts).\n"
		)
	)


def section(job: Job, shown: Shown) -> str:
	match job:
		case Reported(task=task, report=report) if report.findings:
			grouped = classes(report.findings)
			return (
				f"### {task}: {len(report.findings)} input{'s' if len(report.findings) > 1 else ''} "
				f"in {len(grouped)} class{'es' if len(grouped) > 1 else ''}\n\n"
				+ markdown.table(
					(Column("inputs"), Column("class")),
					((str(len(members)), code(category)) for category, members in grouped),
				)
				+ "\n"
				+ "".join(
					f"\n<details><summary>{len(members)} x <code>{escape(category)}</code></summary>\n\n"
					+ "".join(block(finding) for finding in members if (task, finding.name) in shown)
					+ "</details>\n"
					for category, members in grouped
				)
				+ "\n"
			)
		case Reported(task=task, report=report):
			return f"### {task}: {report.result}\n\n{report.table()}\n{report.tail(SEEDED_OUTPUT)}\n"
		case Missing(task=task):
			return f"### {task}: no report\n\nThe job's log is in the run.\n\n"
		case Unreadable(task=task, reason=reason):
			return f"### {task}: unreadable report: {reason}\n\nThe job's log is in the run.\n\n"


def capped(text: str, run: Run) -> str:
	"""`text`, cut to the issue's size limit if the classes and tails alone pass it.

	>>> RUN = Run("https://github.com/o/r", "42", "0123456789abcdef", "main")
	>>> cut = capped("x" * (BODY_LIMIT + 1), RUN)
	>>> len(cut) <= BODY_LIMIT, cut.splitlines()[-1]
	(True, "The comment stops at GitHub's size limit here; the rest is in [the run's artifacts](https://github.com/o/r/actions/runs/42#artifacts).")
	"""
	tail = f"\n\nThe comment stops at GitHub's size limit here; the rest is in [the run's artifacts]({run.url}#artifacts).\n"
	return text if len(text) <= BODY_LIMIT else text[: BODY_LIMIT - len(tail)] + tail


def block(finding: Finding) -> str:
	return (
		f"{code(finding.name)}, {finding.size} bytes: {code(str(finding.summary))}\n"
		f"{fence(finding.hex + finding.cut)}\n\n"
	)
