from typing import TYPE_CHECKING

import pytest

from harness.backends.serde import POSTCARD
from harness.forms import against_postcard, small_n
from harness.measure import GATE_TARGET, Measurement

if TYPE_CHECKING:
	from collections.abc import Callable


def row(backend: str, count: int, flash: int, profile: str = "release") -> Measurement:
	return Measurement(backend, "flat", GATE_TARGET, profile, count, flash, 0, "rustc")


@pytest.mark.parametrize(
	("form", "flashes", "expected"),
	[
		(
			"cbor-static-array",
			(1682, 2000, 3000),
			"| z | cbor-static-array | 1,682 / 1,446 (+16%) | 2,000 / 1,822 (+10%) | 3,000 / 3,334 (-10%) |",
		),
		(
			"cbor-static-intkeys",
			(2150, 2500, 3500),
			"| z | cbor-static-intkeys | 2,150 / 1,446 (+49%) | 2,500 / 1,822 (+37%) | 3,500 / 3,334 (+5%) |",
		),
	],
)
def test_each_form_against_postcard_at_small_n(form: str, flashes: tuple[int, ...], expected: str) -> None:
	assert (
		expected
		in against_postcard(
			[
				*(
					row(POSTCARD.name, count, flash)
					for count, flash in zip((1, 2, 4), (1446, 1822, 3334), strict=True)
				),
				*(row(form, count, flash) for count, flash in zip((1, 2, 4), flashes, strict=True)),
			]
		).splitlines()
	)


def test_a_form_with_no_postcard_row_is_missing() -> None:
	assert (
		"| z | cbor-static-array | missing | missing | missing |"
		in against_postcard([row("cbor-static-array", 1, 1682)]).splitlines()
	)


def test_small_n_reports_a_missing_count() -> None:
	assert (
		"| flat | z | array | cbor-static-array | 4,446 | missing | missing |"
		in small_n([row("cbor-static-array", 1, 4446)]).splitlines()
	)


@pytest.mark.parametrize(
	("render", "header"),
	[
		pytest.param(
			small_n,
			("| shape | opt | form | backend | N=1 | N=2 | N=4 |", "|---|---|---|---|---:|---:|---:|"),
			id="small n",
		),
		pytest.param(
			against_postcard,
			("| opt | backend | N=1 | N=2 | N=4 |", "|---|---|---:|---:|---:|"),
			id="against postcard",
		),
	],
)
def test_a_table_opens_with_its_header_and_alignment(
	render: Callable[[list[Measurement]], str], header: tuple[str, str]
) -> None:
	assert tuple(render([]).splitlines()[:2]) == header
