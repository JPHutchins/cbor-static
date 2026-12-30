"""Count the code, comment, doctest, test and Kani lines of a checkout, and write them under OUT."""

from typing import Annotated
lazy from pathlib import Path

from cyclopts import App, Parameter
from pydantic import TypeAdapter

from harness.lines.report import Counted, counted, left_out, tables
from harness.workspace import ROOT

app = App(help=__doc__)


@app.default
def main(
	out: Annotated[Path, Parameter(help="the directory lines.json and lines.md are written to")],
	root: Annotated[
		Path, Parameter(help="the checkout to count, such as a worktree of another commit")
	] = ROOT,
) -> int:
	found = counted(root)
	out.mkdir(parents=True, exist_ok=True)
	(out / "lines.json").write_bytes(TypeAdapter(tuple[Counted, ...]).dump_json(found, indent=1))
	text = f"{tables(found)}\n\n{left_out(root)}"
	(out / "lines.md").write_text(text + "\n")
	print(text)
	return 0


if __name__ == "__main__":
	app()
