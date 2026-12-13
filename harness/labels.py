"""Informational: the flash a profile's named labels cost, against the conformance crate's generic
types, which capture every other label with ``#[cbor(other)]``.
"""

import sys
from pathlib import Path
from typing import TYPE_CHECKING, Final, NamedTuple

from harness import markdown
from harness.backends.backend import ROOT, Dependency, Local
from harness.backends.cbor_static import CBOR_STATIC, dependency, roundtrip
from harness.elf import sizes
from harness.gate import PROFILE_LABELS
from harness.markdown import Align, Column
from harness.measure import CRATES, GATE_TARGET, HARNESS, PROFILES, build, elf_path, write_crate
from harness.model import Message
from harness.templates import render

if TYPE_CHECKING:
	from collections.abc import Iterable

LABELS_DIR: Final = HARNESS / "labels"
DENY: Final = "\n#[serde(deny_unknown_fields)]"


class Comparison(NamedTuple):
	title: str
	named: str
	generic: str


class Fixture(NamedTuple):
	name: str
	items: str
	conformance: bool = False


COMPARISONS: Final = (
	Comparison("ES256 `COSE_Key`: kty, crv, x, y", "es256_key", "cose::Key"),
	Comparison("CWT: iss, exp, iat and two private claims", "cwt_claims", "cwt::Claims"),
)


def main() -> int:
	text = "\n\n".join(
		(
			f"## Named labels against generic types with `other` (informational), N=1, {GATE_TARGET}",
			table(),
		)
	)
	(HARNESS / "labels.md").write_text(text + "\n")
	print(text)
	return 0


def table() -> str:
	return flashes_table(
		(comparison.title, profile, tuple(flash(fixture, profile) for fixture in fixtures(comparison)))
		for comparison in COMPARISONS
		for profile in PROFILES
	)


def flashes_table(rows: Iterable[tuple[str, str, tuple[int, ...]]]) -> str:
	"""
	>>> print(flashes_table((("A key", "release", (2400, 2500, 2950)), ("A key", "release-s", (2600, 2700, 2500)))))
	| type | opt | named | named, deny_unknown_fields | generic with `other` | the profile type saves |
	|---|---|---:|---:|---:|---:|
	| A key | z | 2,400 | 2,500 | 2,950 | 550 |
	| A key | s | 2,600 | 2,700 | 2,500 | -100 |
	"""
	return markdown.table(
		(
			Column("type"),
			Column("opt"),
			Column("named", Align.NUMBER),
			Column("named, deny_unknown_fields", Align.NUMBER),
			Column("generic with `other`", Align.NUMBER),
			Column("the profile type saves", Align.NUMBER),
		),
		(
			(
				title,
				PROFILE_LABELS[profile],
				f"{named:,}",
				f"{denied:,}",
				f"{generic:,}",
				f"{generic - named:,}",
			)
			for title, profile, (named, denied, generic) in rows
		),
	)


def fixtures(comparison: Comparison) -> tuple[Fixture, Fixture, Fixture]:
	"""
	>>> [f.name for f in fixtures(COMPARISONS[0])]
	['labels-es256_key', 'labels-es256_key-deny', 'labels-es256_key-generic']
	>>> fixtures(COMPARISONS[0])[2].items.splitlines()[0]
	"pub type T0<'a> = cbor_static_conformance::cose::Key<'a>;"
	"""
	return (
		Fixture(f"labels-{comparison.named}", render(f"labels/{comparison.named}.rs", deny="")),
		Fixture(f"labels-{comparison.named}-deny", render(f"labels/{comparison.named}.rs", deny=DENY)),
		Fixture(
			f"labels-{comparison.named}-generic",
			render("labels/generic.rs", path=comparison.generic),
			conformance=True,
		),
	)


def built() -> tuple[Path, ...]:
	"""The ELFs `flash` built, where a run built them."""
	return tuple(
		filter(
			Path.is_file,
			(
				elf_path(LABELS_DIR, GATE_TARGET, profile, fixture.name)
				for comparison in COMPARISONS
				for fixture in fixtures(comparison)
				for profile in PROFILES
			),
		)
	)


def flash(fixture: Fixture, profile: str) -> int:
	build(
		write_crate(
			CRATES / "labels" / fixture.name,
			{
				"Cargo.toml": render(
					"Cargo.toml",
					name=fixture.name,
					dependencies="\n".join(
						(
							dependency(),
							*(
								(
									str(
										Dependency(
											"cbor-static-conformance", Local(ROOT / "cbor-static-conformance")
										)
									),
								)
								if fixture.conformance
								else ()
							),
						)
					),
				),
				"src/main.rs": render(
					"main.rs",
					attributes="",
					prelude=CBOR_STATIC.prelude,
					items=fixture.items + "\n" + roundtrip(Message("T0", ())),
					calls="    black_box(roundtrip_t0(input, out));",
				),
			},
		),
		GATE_TARGET,
		profile,
		(),
		LABELS_DIR,
	)
	return sizes(elf_path(LABELS_DIR, GATE_TARGET, profile, fixture.name)).flash


if __name__ == "__main__":
	sys.exit(main())
