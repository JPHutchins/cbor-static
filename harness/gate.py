"""The size gate over the swept results, plus informational comparisons and a report."""

import csv
import sys
from typing import TYPE_CHECKING, Final, NamedTuple

from harness import markdown
from harness.backends import BACKENDS
from harness.backends.backend import ROOT
from harness.backends.cbor_static import CBOR_STATIC, CBOR_STATIC_ONESHOT, CBOR_STATIC_REPR
from harness.backends.cbor_static_serde import CBOR_STATIC_SERDE
from harness.backends.minicbor import MINICBOR_HAND_TEXTKEYS
from harness.backends.serde import MINICBOR_SERDE
from harness.elf import symbols
from harness.fit import Fit, fits
from harness.generate import crate_name
from harness.markdown import Align, Column
from harness.measure import (
	GATE_TARGET,
	HARNESS,
	INFORMATIONAL_TARGET,
	PROFILES,
	SWEPT,
	Measurement,
	elf_label,
	elf_path,
	swept,
	swept_elf,
	target_dir,
)
from harness.model import SHAPES
from harness.sweep import RESULTS, results_path

if TYPE_CHECKING:
	from collections.abc import Callable, Iterable
	from pathlib import Path

	from harness.backends.backend import Backend
	from harness.elf import Symbol

MARGINAL_REDUCTION: Final = 0.30
FIXED_ALLOWANCE: Final = 2048
OVERHEAD_LIMIT: Final = 0.10
SERDE_MARGIN: Final = 0.10
PROFILE_LABELS: Final = {"release": "z", "release-s": "s"}


class Verdict(NamedTuple):
	shape: str
	profile: str
	marginal: float
	baseline_marginal: float
	fixed: float
	baseline_fixed: float

	@property
	def reduction(self) -> float:
		return 1 - self.marginal / self.baseline_marginal

	@property
	def passes(self) -> bool:
		"""
		>>> Verdict("rich", "release", 700.0, 1000.0, 9000.0, 7000.0).passes
		True
		>>> Verdict("rich", "release", 701.0, 1000.0, 9000.0, 7000.0).passes
		False
		>>> Verdict("rich", "release", 500.0, 1000.0, 9049.0, 7000.0).passes
		False
		"""
		return self.reduction >= MARGINAL_REDUCTION and self.fixed <= self.baseline_fixed + FIXED_ALLOWANCE


class SlopeVerdict(NamedTuple):
	"""cbor-static's serde layer costs about what minicbor-serde costs per type."""

	shape: str
	profile: str
	marginal: float
	baseline_marginal: float

	@property
	def margin(self) -> float:
		return self.marginal / self.baseline_marginal - 1

	@property
	def passes(self) -> bool:
		"""
		>>> SlopeVerdict("flat", "release", 1100.0, 1000.0).passes, SlopeVerdict("flat", "release", 1101.0, 1000.0).passes
		(True, False)
		"""
		return self.marginal <= self.baseline_marginal * (1 + SERDE_MARGIN)


class Missing(NamedTuple):
	"""A verdict that a fit is missing for, which never passes."""

	shape: str
	profile: str
	gated: str
	baseline: str

	@property
	def passes(self) -> bool:
		return False

	def row(self, columns: int) -> tuple[str, ...]:
		"""
		>>> Missing("flat", "release", "a", "b").row(4)
		('missing a or b for flat/release', '', '', '❌')
		"""
		return (
			f"missing {self.gated} or {self.baseline} for {self.shape}/{self.profile}",
			*("",) * (columns - 2),
			"❌",
		)


class Flashes(NamedTuple):
	gated: int
	baseline: int

	def __str__(self) -> str:
		"""
		>>> str(Flashes(7604, 6075))
		'7,604 / 6,075'
		"""
		return f"{self.gated:,} / {self.baseline:,}"


def main() -> int:
	text, passed = report(complete(load()), lambda m: m.flash)
	(HARNESS / "report.md").write_text(text + "\n")
	print(text)
	return 0 if passed else 1


def load(results: Path = RESULTS) -> list[Measurement]:
	return [
		Measurement(
			backend=row["backend"],
			shape=row["shape"],
			target=row["target"],
			profile=row["profile"],
			message_count=int(row["message_count"]),
			flash=int(row["flash"]),
			research=int(row["research"]),
			rustc=row["rustc"],
		)
		for path in sorted(
			results_path(target, shape, backend, results)
			for target, backends in SWEPT.items()
			for shape in SHAPES
			for backend in backends
		)
		if path.is_file()
		for row in csv.DictReader(path.read_text().splitlines())
	]


def complete(rows: list[Measurement]) -> list[Measurement]:
	"""The rows of every firmware that the sweeps declare, the informational target's only if it has any.

	Raises:
		SystemExit: a declared firmware has no row.
	"""
	declared = swept(
		tuple(BACKENDS.values()), tuple({GATE_TARGET: None} | dict.fromkeys(m.target for m in rows))
	)
	measured = {swept_elf(BACKENDS[m.backend], m.shape, m.target, m.profile, m.message_count) for m in rows}
	if missing := tuple(elf for elf in declared if elf not in measured):
		raise SystemExit(
			f"{len(missing)} of the {len(declared)} results to read are missing, such as {elf_label(missing[0])}'s: "
			"measure them with `camas harness.firmware`"
		)
	return rows


def report(rows: list[Measurement], measure: Callable[[Measurement], int]) -> tuple[str, bool]:
	found = fits(rows, measure)
	results = verdicts(found, GATE_TARGET)
	compilers = built_by(rows, (CBOR_STATIC.name, MINICBOR_HAND_TEXTKEYS.name))
	serde_compilers = built_by(rows, (CBOR_STATIC_SERDE.name, MINICBOR_SERDE.name))
	slopes = serde_verdicts(found)
	size_passes = len(compilers) == 1 and all(v.passes for v in results)
	serde_passes = len(serde_compilers) == 1 and all(v.passes for v in slopes)
	text = "\n\n".join(
		(
			f"## Size gate: {'PASS' if size_passes else 'FAIL'}",
			f"Flash = every allocated PROGBITS section; {GATE_TARGET}; gated and baseline built by: {' AND '.join(sorted(compilers))}",
			verdict_table(results),
			f"## Serde size gate: {'PASS' if serde_passes else 'FAIL'}",
			f"{GATE_TARGET}; both built by: {' AND '.join(sorted(serde_compilers))}",
			slope_table(slopes),
			f"### Size gate rule on {INFORMATIONAL_TARGET} (informational: not part of the verdict)",
			verdict_table(verdicts(found, INFORMATIONAL_TARGET))
			if any(f.target == INFORMATIONAL_TARGET for f in found)
			else "Not measured: run `harness.sweep_v6m`.",
			f"### Small N: flash at N=1 and N=2, {GATE_TARGET}",
			small_n(rows, measure),
			f"### Fits, {GATE_TARGET}",
			fit_table(found, GATE_TARGET),
			f"### Fits, research measure (.text + .rodata + .data), {GATE_TARGET}",
			fit_table(fits(rows, lambda m: m.research), GATE_TARGET),
			"### Glue enums vs `#[repr(C, u8)]` tables",
			comparison(found, CBOR_STATIC_REPR.name, CBOR_STATIC.name, "repr vs glue"),
			f"### Resumability overhead; a marginal over {OVERHEAD_LIMIT:.0%} means ask the user",
			comparison(found, CBOR_STATIC.name, CBOR_STATIC_ONESHOT.name, "resumable vs one-shot"),
			f"### Fits, {INFORMATIONAL_TARGET} (informational)",
			fit_table(found, INFORMATIONAL_TARGET),
			f"### Fixed cost: largest symbols at N=1, flat, opt-level z, {GATE_TARGET}",
			breakdown((CBOR_STATIC, MINICBOR_HAND_TEXTKEYS)),
		)
	)
	return text, size_passes and serde_passes


def breakdown(backends: tuple[Backend, ...]) -> str:
	return breakdown_table(
		(backend.name, symbol)
		for backend in backends
		for symbol in sorted(
			symbols(
				ROOT,
				elf_path(
					target_dir(backend.name, "flat", GATE_TARGET),
					GATE_TARGET,
					"release",
					crate_name("flat", backend, 1),
				),
			),
			key=lambda s: s.size,
			reverse=True,
		)[:12]
	)


def breakdown_table(rows: Iterable[tuple[str, Symbol]]) -> str:
	"""
	>>> from harness.elf import Symbol
	>>> print(breakdown_table((("a", Symbol("f" * 89 + "gh", 0, 1234)), ("b", Symbol("g", 0, 5)))))
	| backend | symbol | bytes |
	|---|---|---:|
	| a | `fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffg` | 1,234 |
	| b | `g` | 5 |
	"""
	return markdown.table(
		(Column("backend"), Column("symbol"), Column("bytes", Align.NUMBER)),
		((backend, f"`{symbol.name[:90]}`", f"{symbol.size:,}") for backend, symbol in rows),
	)


def verdicts(found: list[Fit], target: str) -> tuple[Verdict | Missing, ...]:
	return tuple(
		Verdict(shape, profile, gated.per_type, baseline.per_type, gated.intercept, baseline.intercept)
		if (gated := find(found, CBOR_STATIC.name, shape, profile, target))
		and (baseline := find(found, MINICBOR_HAND_TEXTKEYS.name, shape, profile, target))
		else Missing(shape, profile, CBOR_STATIC.name, MINICBOR_HAND_TEXTKEYS.name)
		for shape in SHAPES
		for profile in PROFILES
	)


def built_by(rows: list[Measurement], backends: tuple[str, ...]) -> set[str]:
	"""The compilers that built `backends`' rows on the gate target, which one compiler must have.

	>>> rows = [Measurement(b, "flat", GATE_TARGET, "release", 1, 0, 0, c) for b, c in (("a", "x"), ("b", "y"), ("c", "z"))]
	>>> sorted(built_by(rows, ("a", "b")))
	['x', 'y']
	"""
	return {m.rustc for m in rows if m.target == GATE_TARGET and m.backend in backends}


def serde_verdicts(found: list[Fit]) -> tuple[SlopeVerdict | Missing, ...]:
	return tuple(
		SlopeVerdict(shape, profile, gated.per_type, baseline.per_type)
		if (gated := find(found, CBOR_STATIC_SERDE.name, shape, profile))
		and (baseline := find(found, MINICBOR_SERDE.name, shape, profile))
		else Missing(shape, profile, CBOR_STATIC_SERDE.name, MINICBOR_SERDE.name)
		for shape in SHAPES
		for profile in PROFILES
	)


def slope_table(results: tuple[SlopeVerdict | Missing, ...]) -> str:
	"""
	>>> print(slope_table((SlopeVerdict("flat", "release", 1100.0, 1000.0), SlopeVerdict("rich", "release-s", 1101.4, 1000.0), Missing("flat", "release", "a", "b"))))
	| shape | opt | marginal: cbor-static-serde / minicbor-serde | margin (need ≤ +10%) | pass |
	|---|---|---:|---:|---|
	| flat | z | 1,100 / 1,000 | +10.0% | ✅ |
	| rich | s | 1,101 / 1,000 | +10.1% | ❌ |
	| missing a or b for flat/release | | | | ❌ |
	"""
	return markdown.table(
		(
			Column("shape"),
			Column("opt"),
			Column(f"marginal: {CBOR_STATIC_SERDE.name} / {MINICBOR_SERDE.name}", Align.NUMBER),
			Column(f"margin (need ≤ {SERDE_MARGIN:+.0%})", Align.NUMBER),
			Column("pass"),
		),
		map(slope_row, results),
	)


def slope_row(result: SlopeVerdict | Missing) -> tuple[str, ...]:
	match result:
		case SlopeVerdict():
			return (
				result.shape,
				PROFILE_LABELS[result.profile],
				f"{result.marginal:,.0f} / {result.baseline_marginal:,.0f}",
				f"{result.margin:+.1%}",
				"✅" if result.passes else "❌",
			)
		case Missing():
			return result.row(5)


def fit_table(found: list[Fit], target: str) -> str:
	"""
	>>> print(fit_table([Fit("b", "rich", "t", "release", 2112.4, 281.6, 10898), Fit("a", "rich", "t", "release", 1000.0, 200.0, 7400), Fit("a", "flat", "t", "release-s", 1.0, 2.0, 65), Fit("a", "flat", "u", "release", 9.0, 9.0, 9)], "t"))
	| shape | opt | backend | fixed (B) | marginal (B/type) | flash @ N=32 (B) |
	|---|---|---|---:|---:|---:|
	| flat | s | a | 1 | 2 | 65 |
	| rich | z | a | 1,000 | 200 | 7,400 |
	| rich | z | b | 2,112 | 282 | 10,898 |
	"""
	rows = sorted((f for f in found if f.target == target), key=lambda f: (f.shape, f.profile, f.per_type))
	return markdown.table(
		(
			Column("shape"),
			Column("opt"),
			Column("backend"),
			Column("fixed (B)", Align.NUMBER),
			Column("marginal (B/type)", Align.NUMBER),
			Column("flash @ N=32 (B)", Align.NUMBER),
		),
		(
			(
				f.shape,
				PROFILE_LABELS[f.profile],
				f.backend,
				f"{f.intercept:,.0f}",
				f"{f.per_type:,.0f}",
				f"{f.flash_n32:,}",
			)
			for f in rows
		),
	)


def verdict_table(results: tuple[Verdict | Missing, ...]) -> str:
	"""
	>>> print(verdict_table((Verdict("rich", "release", 700.0, 1000.0, 9000.0, 7000.0), Verdict("flat", "release-s", 701.0, 1000.0, 9000.5, 6900.0), Missing("flat", "release", "a", "b"))))
	| shape | opt | marginal: cbor-static / baseline | reduction (need ≥ 30%) | fixed: cbor-static / baseline + 2,048 | pass |
	|---|---|---:|---:|---:|---|
	| rich | z | 700 / 1,000 | 30.0% | 9,000 / 9,048 | ✅ |
	| flat | s | 701 / 1,000 | 29.9% | 9,000 / 8,948 | ❌ |
	| missing a or b for flat/release | | | | | ❌ |
	"""
	return markdown.table(
		(
			Column("shape"),
			Column("opt"),
			Column("marginal: cbor-static / baseline", Align.NUMBER),
			Column(f"reduction (need ≥ {MARGINAL_REDUCTION:.0%})", Align.NUMBER),
			Column(f"fixed: cbor-static / baseline + {FIXED_ALLOWANCE:,}", Align.NUMBER),
			Column("pass"),
		),
		map(verdict_row, results),
	)


def verdict_row(result: Verdict | Missing) -> tuple[str, ...]:
	match result:
		case Verdict():
			return (
				result.shape,
				PROFILE_LABELS[result.profile],
				f"{result.marginal:,.0f} / {result.baseline_marginal:,.0f}",
				f"{result.reduction:.1%}",
				f"{result.fixed:,.0f} / {result.baseline_fixed + FIXED_ALLOWANCE:,.0f}",
				"✅" if result.passes else "❌",
			)
		case Missing():
			return result.row(6)


def comparison(found: list[Fit], backend: str, against: str, label: str) -> str:
	"""Each shape and opt level both backends were fitted at.

	>>> print(comparison([Fit("a", "flat", GATE_TARGET, "release", 2100.0, 220.0, 0), Fit("b", "flat", GATE_TARGET, "release", 2000.0, 200.0, 0), Fit("a", "rich", GATE_TARGET, "release", 1.0, 1.0, 0)], "a", "b", "a vs b"))
	| shape | opt | a vs b: marginal | a vs b: fixed (B) |
	|---|---|---:|---:|
	| flat | z | +10.0% | +100 |
	"""
	return markdown.table(
		(
			Column("shape"),
			Column("opt"),
			Column(f"{label}: marginal", Align.NUMBER),
			Column(f"{label}: fixed (B)", Align.NUMBER),
		),
		(
			(
				shape,
				PROFILE_LABELS[profile],
				f"{a.per_type / b.per_type - 1:+.1%}",
				f"{a.intercept - b.intercept:+,.0f}",
			)
			for shape in SHAPES
			for profile in PROFILES
			if (a := find(found, backend, shape, profile)) and (b := find(found, against, shape, profile))
		),
	)


def small_n(rows: list[Measurement], measure: Callable[[Measurement], int]) -> str:
	"""
	>>> rows = [Measurement(b, "flat", GATE_TARGET, "release", n, f, 0, "r") for b, n, f in ((CBOR_STATIC.name, 1, 7604), (CBOR_STATIC.name, 2, 8154), (MINICBOR_HAND_TEXTKEYS.name, 1, 6075), (MINICBOR_HAND_TEXTKEYS.name, 2, 8723), (CBOR_STATIC.name, 4, 1))]
	>>> print(small_n(rows, lambda m: m.flash))
	| shape | opt | N=1: cbor-static / baseline | N=2: cbor-static / baseline | first measured N where cbor-static is smaller |
	|---|---|---:|---:|---:|
	| flat | z | 7,604 / 6,075 | 8,154 / 8,723 | 2 |
	| flat | s | missing | missing | none |
	| rich | z | missing | missing | none |
	| rich | s | missing | missing | none |
	"""
	return markdown.table(
		(
			Column("shape"),
			Column("opt"),
			Column("N=1: cbor-static / baseline", Align.NUMBER),
			Column("N=2: cbor-static / baseline", Align.NUMBER),
			Column("first measured N where cbor-static is smaller", Align.NUMBER),
		),
		(
			(
				shape,
				PROFILE_LABELS[profile],
				str(flashes.get(1, "missing")),
				str(flashes.get(2, "missing")),
				str(crossover(flashes) or "none"),
			)
			for shape in SHAPES
			for profile in PROFILES
			for flashes in (paired(rows, measure, shape, profile),)
		),
	)


def paired(
	rows: list[Measurement], measure: Callable[[Measurement], int], shape: str, profile: str
) -> dict[int, Flashes]:
	return {
		count: Flashes(gated[count], baseline[count])
		for gated, baseline in (
			(
				by_count(rows, measure, CBOR_STATIC.name, shape, profile),
				by_count(rows, measure, MINICBOR_HAND_TEXTKEYS.name, shape, profile),
			),
		)
		for count in sorted(gated.keys() & baseline.keys())
	}


def by_count(
	rows: list[Measurement], measure: Callable[[Measurement], int], backend: str, shape: str, profile: str
) -> dict[int, int]:
	return {
		m.message_count: measure(m)
		for m in rows
		if (m.backend, m.shape, m.profile, m.target) == (backend, shape, profile, GATE_TARGET)
	}


def crossover(flashes: dict[int, Flashes]) -> int | None:
	"""
	>>> crossover({1: Flashes(7604, 6075), 2: Flashes(8154, 8723), 4: Flashes(9256, 9833)})
	2
	>>> crossover({1: Flashes(2, 1), 2: Flashes(2, 2)}) is None
	True
	"""
	return next((count for count, f in sorted(flashes.items()) if f.gated < f.baseline), None)


def find(
	found: Iterable[Fit], backend: str, shape: str, profile: str, target: str = GATE_TARGET
) -> Fit | None:
	return next(
		(f for f in found if (f.backend, f.shape, f.profile, f.target) == (backend, shape, profile, target)),
		None,
	)


if __name__ == "__main__":
	sys.exit(main())
