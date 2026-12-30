lazy from pathlib import Path

import pytest

from harness import banned, measure
from harness.banned import RULES
from harness.features import COUNTS, declared, fixture_name


def test_only_the_exempt_templates_are_left_out() -> None:
	excluded = RULES["panics"].excluded
	assert {elf.name for elf in set(declared()) - set(declared(excluded))} == {
		fixture_name(template, count) for template in excluded for count in COUNTS
	}


@pytest.mark.parametrize("rule", RULES)
def test_a_missing_elf_is_refused_before_a_control_is_built(
	rule: str, monkeypatch: pytest.MonkeyPatch
) -> None:
	def never_built(*_: object) -> tuple[Path, ...]:
		return (measure.HARNESS / "never-built",)

	def refuse_to_build(*_: object) -> None:
		pytest.fail("a control was built")

	monkeypatch.setattr(banned, "swept", never_built)
	monkeypatch.setattr(measure, "cargo", refuse_to_build)
	with pytest.raises(SystemExit, match=r"ELFs to read are missing.*`camas harness\.firmware`"):
		banned.main(RULES[rule])
