"""The verdict over the swept gate ELFs and the feature fixtures: at least 512 B of fixed-cost
slack in every thumbv7m cell, every feature's ops absent from the gate ELFs and linked by a positive
control, and each feature's cost, which is reported, not gated.
"""

import sys
from typing import TYPE_CHECKING, Final

from harness import markdown
from harness.feature_rows import FEATURES
from harness.features import load as load_costs
from harness.fit import fits
from harness.gate import FIXED_ALLOWANCE, PROFILE_LABELS, Verdict, load, verdicts
from harness.markdown import Align, Column
from harness.measure import GATE_TARGET, HARNESS, PROFILES
from harness.unused import check

if TYPE_CHECKING:
	from collections.abc import Mapping

	from harness.feature_rows import Feature
	from harness.features import Cost

SLACK: Final = 512
ENGINE: Final = "cbor_static::engine::"


def main() -> int:
	results = verdicts(fits(load(), lambda m: m.flash), GATE_TARGET)
	slacks = tuple(v for v in results if isinstance(v, Verdict))
	unused = check()
	passed = len(slacks) == len(results) and all(slack(v) >= SLACK for v in slacks) and unused.passed
	text = "\n\n".join(
		(
			f"## Feature costs: {'PASS' if passed else 'FAIL'}",
			f"### Fixed-cost slack, {GATE_TARGET} (need ≥ {SLACK:,} B in every cell)",
			slack_table(slacks),
			"### Zero when unused",
			unused.table(),
			f"### Cost when used, {GATE_TARGET}: fixture minus reference (reported, not gated)",
			cost_table(),
		)
	)
	(HARNESS / "feature_costs.md").write_text(text + "\n")
	print(text)
	return 0 if passed else 1


def slack(verdict: Verdict) -> float:
	"""
	>>> slack(Verdict("rich", "release", 500.0, 1000.0, 8000.0, 6600.0))
	648.0
	"""
	return verdict.baseline_fixed + FIXED_ALLOWANCE - verdict.fixed


def slack_table(slacks: tuple[Verdict, ...]) -> str:
	"""
	>>> print(slack_table((Verdict("rich", "release", 500.0, 1000.0, 8000.0, 6600.0), Verdict("flat", "release-s", 1.0, 1.0, 8800.4, 6900.0))))
	| shape | opt | fixed (B) | ceiling: baseline + 2,048 | slack (B) | pass |
	|---|---|---:|---:|---:|---|
	| rich | z | 8,000 | 8,648 | 648 | ✅ |
	| flat | s | 8,800 | 8,948 | 148 | ❌ |
	"""
	return markdown.table(
		(
			Column("shape"),
			Column("opt"),
			Column("fixed (B)", Align.NUMBER),
			Column(f"ceiling: baseline + {FIXED_ALLOWANCE:,}", Align.NUMBER),
			Column("slack (B)", Align.NUMBER),
			Column("pass"),
		),
		(
			(
				v.shape,
				PROFILE_LABELS[v.profile],
				f"{v.fixed:,.0f}",
				f"{v.baseline_fixed + FIXED_ALLOWANCE:,.0f}",
				f"{slack(v):,.0f}",
				"✅" if slack(v) >= SLACK else "❌",
			)
			for v in slacks
		),
	)


def cost_table() -> str:
	return costs_table(FEATURES, {(cost.feature, cost.profile): cost for cost in load_costs()})


def costs_table(features: tuple[Feature, ...], costs: Mapping[tuple[str, str], Cost]) -> str:
	"""
	>>> from harness.feature_rows import Feature
	>>> from harness.features import Cost
	>>> costs = {(name, p): Cost(name, p, fixed, per_type) for name in "fg" for p, fixed, per_type in (("release", 120, 3.25), ("release-s", -4, -0.5))}
	>>> print(costs_table((Feature("f", "f.rs", "ref.rs", (f"{ENGINE}enc_f", "other::g")), Feature("g", "g.rs", "ref.rs", ())), costs))
	| feature | reference | fixed, N=1 (z) | per type, N=1→8 (z) | fixed, N=1 (s) | per type, N=1→8 (s) | ops statics |
	|---|---|---:|---:|---:|---:|---|
	| f | `ref.rs` | +120 | +3.2 | -4 | -0.5 | `enc_f`, `other::g` |
	| g | `ref.rs` | +120 | +3.2 | -4 | -0.5 | |
	"""
	return markdown.table(
		(
			Column("feature"),
			Column("reference"),
			*(
				column
				for p in PROFILES
				for column in (
					Column(f"fixed, N=1 ({PROFILE_LABELS[p]})", Align.NUMBER),
					Column(f"per type, N=1→8 ({PROFILE_LABELS[p]})", Align.NUMBER),
				)
			),
			Column("ops statics"),
		),
		(
			(
				feature.name,
				f"`{feature.reference}`",
				*(
					cell
					for p in PROFILES
					for cell in (
						f"{costs[feature.name, p].fixed:+,}",
						f"{costs[feature.name, p].per_type:+,.1f}",
					)
				),
				", ".join(f"`{symbol.removeprefix(ENGINE)}`" for symbol in feature.symbols),
			)
			for feature in features
		),
	)


if __name__ == "__main__":
	sys.exit(main())
