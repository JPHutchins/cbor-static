"""The rolling issue on GitHub: a failing run updates it, or opens it if none is open, and comments
its failing inputs; a clean run on the default branch closes every open one.
"""

import subprocess
from typing import Final, NamedTuple
lazy from pathlib import Path

from pydantic import BaseModel, ConfigDict, TypeAdapter


class Issue(BaseModel):
	"""An issue as GitHub's REST API lists it, which lists pull requests too."""

	model_config = ConfigDict(extra="ignore", frozen=True)
	number: int
	pull_request: object | None = None


ISSUES: Final = TypeAdapter(tuple[Issue, ...])


class Update(NamedTuple):
	number: int


class Open(NamedTuple):
	pass


type Target = Update | Open


def failing(repository: str, label: str, title: str, body: Path, comment: Path) -> int:
	match target(listed(repository, label)):
		case Update(number=number):
			gh(
				"-X",
				"PATCH",
				f"repos/{repository}/issues/{number}",
				"-f",
				f"title={title}",
				"-F",
				f"body=@{body}",
			)
		case Open():
			number = Issue.model_validate_json(
				gh(
					f"repos/{repository}/issues",
					"-f",
					f"title={title}",
					"-F",
					f"body=@{body}",
					"-f",
					f"labels[]={label}",
				)
			).number
	gh(f"repos/{repository}/issues/{number}/comments", "-F", f"body=@{comment}")
	return number


def clean(repository: str, label: str, run_url: str) -> tuple[int, ...]:
	numbers = closing(listed(repository, label))
	for number in numbers:
		gh(f"repos/{repository}/issues/{number}/comments", "-f", f"body=Closed by the clean run {run_url}.")
		gh(
			"-X",
			"PATCH",
			f"repos/{repository}/issues/{number}",
			"-f",
			"state=closed",
			"-f",
			"state_reason=completed",
		)
	return numbers


def target(listed: tuple[Issue, ...]) -> Target:
	"""
	>>> target((Issue(number=3, pull_request={}), Issue(number=5), Issue(number=7)))
	Update(number=5)
	>>> target((Issue(number=3, pull_request={}),))
	Open()
	"""
	return next((Update(issue.number) for issue in listed if issue.pull_request is None), Open())


def closing(listed: tuple[Issue, ...]) -> tuple[int, ...]:
	"""
	>>> closing((Issue(number=3, pull_request={}), Issue(number=5), Issue(number=7)))
	(5, 7)
	"""
	return tuple(issue.number for issue in listed if issue.pull_request is None)


def listed(repository: str, label: str) -> tuple[Issue, ...]:
	return ISSUES.validate_json(
		gh("-X", "GET", f"repos/{repository}/issues", "-f", f"labels={label}", "-f", "state=open")
	)


def gh(*arguments: str) -> str:
	return subprocess.run(("gh", "api", *arguments), stdout=subprocess.PIPE, text=True, check=True).stdout
