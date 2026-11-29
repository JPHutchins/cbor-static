"""R-009: every vocabulary feature beyond the harness's is reached through its own ops tables. The
gate ELFs link none of them, a positive control links them all, and each feature's fixed and
per-type flash is its fixture's delta against a reference fixture that lacks only the feature.
"""

import csv
import tomllib
from pathlib import Path
from typing import TYPE_CHECKING, Annotated, Final, NamedTuple

from cyclopts import App, Parameter

from harness.backends.backend import ROOT, path_dependency
from harness.backends.cbor_static import CBOR_STATIC, ROUNDTRIP, roundtrip
from harness.elf import sizes
from harness.feature_rows import (
	ALLOC,
	BY_TEMPLATE,
	EMBEDDED_IO,
	FEATURES,
	NIGHTLY,
	REFERENCE_DECODINGS,
	Feature,
)
from harness.measure import CRATES, GATE_TARGET, HARNESS, PROFILES, build, elf_path, write_crate
from harness.model import Message
from harness.templates import render

if TYPE_CHECKING:
	from collections.abc import Sequence

MANIFEST: Final = tomllib.loads((ROOT / "cbor-static" / "Cargo.toml").read_text())
FEATURES_DIR: Final = HARNESS / "features"
COUNTS: Final = (1, 8)


class Cost(NamedTuple):
	feature: str
	profile: str
	fixed: int
	per_type: float


app = App(help=__doc__)


@app.default
def main(feature: Annotated[str, Parameter(choices=tuple(BY_TEMPLATE))]) -> int:
	costs = [cost(BY_TEMPLATE[feature], profile) for profile in PROFILES]
	FEATURES_DIR.mkdir(parents=True, exist_ok=True)
	with (FEATURES_DIR / f"{feature}.csv").open("w", newline="") as handle:
		writer = csv.writer(handle)
		writer.writerow(Cost._fields)
		writer.writerows(costs)
	for row in costs:
		print(row)
	return 0


def cost(feature: Feature, profile: str) -> Cost:
	"""The feature's fixed flash at N=1 and its per-type flash from N=1 to N=8, both as deltas
	against the reference.
	"""
	fixed, at_eight = (
		flash(feature.template, count, feature, profile) - flash(feature.reference, count, feature, profile)
		for count in COUNTS
	)
	return Cost(feature.name, profile, fixed, (at_eight - fixed) / (COUNTS[1] - COUNTS[0]))


def flash(template: str, count: int, feature: Feature, profile: str) -> int:
	"""Flash of a firmware round-tripping `count` types made from `template`, built as `feature`'s."""
	return sizes(
		fixture(
			fixture_name(template, count),
			(template,) * count,
			feature.template,
			profile,
			feature.cargo_features,
		)
	).flash


def decoding(template: str) -> str:
	"""
	>>> decoding("strict"), decoding("struct"), decoding("struct_decode")
	('roundtrip_strict', 'roundtrip', 'decode_only')
	"""
	return (
		BY_TEMPLATE[template].decoding
		if template in BY_TEMPLATE
		else REFERENCE_DECODINGS.get(template, ROUNDTRIP)
	)


def fixture_name(template: str, count: int) -> str:
	return f"r009-{template}-n{count}"


def built(excluded: frozenset[str] = frozenset()) -> tuple[Path, ...]:
	"""The ELFs `cost` built for every feature but the `excluded` templates, and its reference, where
	a run built them.
	"""
	return tuple(
		filter(
			Path.is_file,
			(
				elf_path(FEATURES_DIR / feature.template, GATE_TARGET, profile, fixture_name(template, count))
				for feature in FEATURES
				if feature.template not in excluded
				for template in (feature.template, feature.reference)
				for count in COUNTS
				for profile in PROFILES
			),
		)
	)


def fixture(
	name: str, templates: Sequence[str], cell: str, profile: str, cargo_features: tuple[str, ...] = ()
) -> Path:
	"""Builds a firmware whose type `T{i}` comes from `templates[i]`, with `cargo_features` of
	cbor-static; returns its ELF.
	"""
	target_dir = FEATURES_DIR / cell
	build(
		write_crate(
			CRATES / "features" / cell / name,
			{
				"Cargo.toml": render("Cargo.toml", name=name, dependencies=dependencies(cargo_features)),
				**pinned(cargo_features),
				"src/main.rs": render(
					"main.rs",
					attributes="#![feature(f16)]" if NIGHTLY in cargo_features else "",
					prelude=CBOR_STATIC.prelude
					+ (render("allocator.rs") if ALLOC in cargo_features else "")
					+ (render("embedded_io.rs") if EMBEDDED_IO in cargo_features else ""),
					items="\n".join(
						render(f"features/{template}.rs", i=str(index), **positional_fields(index))
						+ "\n"
						+ roundtrip(Message(f"T{index}", ()), decoding(template))
						for index, template in enumerate(templates)
					),
					calls="\n".join(
						f"    black_box(roundtrip_t{index}(input, out));" for index in range(len(templates))
					),
				),
			},
		),
		GATE_TARGET,
		profile,
		(),
		target_dir,
	)
	return elf_path(target_dir, GATE_TARGET, profile, name)


def positional_fields(index: int) -> dict[str, str]:
	"""Field types ``f0``, ``f1`` and ``f2`` for template type ``index``, one bit of it each, with type 0
	shaped as the ``struct`` reference's fields. Positional types carry no names, so this is what
	keeps their descriptors from merging across a fixture's types.

	>>> positional_fields(0)
	{'f0': 'u32', 'f1': 'u32', 'f2': 'Option<u32>'}
	>>> positional_fields(5)
	{'f0': 'Option<u32>', 'f1': 'u32', 'f2': 'u32'}
	>>> len({tuple(positional_fields(index).values()) for index in range(COUNTS[-1])}) == COUNTS[-1]
	True
	"""
	return {f"f{bit}": "Option<u32>" if (index >> bit & 1) != (bit == 2) else "u32" for bit in range(3)}


def dependencies(cargo_features: tuple[str, ...]) -> str:
	"""cbor-static with `cargo_features`, and each crate they enable at cbor-static's own version of
	it, so the firmware can name its types.

	>>> from harness.feature_rows import HEAPLESS
	>>> print(dependencies((HEAPLESS,)).splitlines()[1])
	heapless = { version = "0.9.3", default-features = false }
	"""
	return "\n".join(
		(
			path_dependency("cbor-static", ROOT / "cbor-static", cargo_features),
			*(
				f'{crate} = {{ version = "{MANIFEST["dependencies"][crate]["version"]}", default-features = false }}'
				for crate in (
					enabled.removeprefix("dep:")
					for feature in cargo_features
					for enabled in MANIFEST["features"][feature]
					if enabled.startswith("dep:")
				)
			),
		)
	)


def pinned(cargo_features: tuple[str, ...]) -> dict[str, str]:
	"""The `rust-toolchain.toml` that selects the nightly toolchain, for a crate that needs it.

	>>> pinned(()), pinned((NIGHTLY,)) == nightly_pin()
	({}, True)
	"""
	return nightly_pin() if NIGHTLY in cargo_features else {}


def nightly_pin() -> dict[str, str]:
	"""The pinned nightly's `rust-toolchain.toml`, for a crate: the toolchain proxy takes the one
	nearest the crate.

	>>> "channel" in nightly_pin()["rust-toolchain.toml"]
	True
	"""
	return {"rust-toolchain.toml": (ROOT / NIGHTLY / "rust-toolchain.toml").read_text()}


def load() -> list[Cost]:
	return [
		Cost(row["feature"], row["profile"], int(row["fixed"]), float(row["per_type"]))
		for feature in FEATURES
		for row in csv.DictReader((FEATURES_DIR / f"{feature.template}.csv").read_text().splitlines())
	]


if __name__ == "__main__":
	app()
