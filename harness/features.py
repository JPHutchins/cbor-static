"""Every vocabulary feature beyond the harness's is reached through its own ops tables. The
gate ELFs link none of them, a positive control links them all, and each feature's fixed and
per-type flash is its fixture's delta against a reference fixture that lacks only the feature.
"""

import csv
import tomllib
from functools import cache
from pathlib import Path
from typing import TYPE_CHECKING, Annotated, Final, NamedTuple

from cyclopts import App, Parameter

from harness.backends.backend import ROOT, Dependency, Registry
from harness.backends.cbor_static import CBOR_STATIC, ROUNDTRIP, dependency, roundtrip
from harness.elf import sizes
from harness.feature_rows import (
	ALLOC,
	BY_CARGO_SET,
	BY_TEMPLATE,
	EMBEDDED_IO,
	FEATURES,
	NIGHTLY,
	REFERENCE_DECODINGS,
	Feature,
	cargo_set,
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
def main(
	cargo_features: Annotated[
		str, Parameter(choices=tuple(BY_CARGO_SET), help="the set of cargo features whose firmware to build")
	],
) -> int:
	"""Measure every feature that builds with one set of cargo features, for the report."""
	costs = measured(BY_CARGO_SET[cargo_features])
	FEATURES_DIR.mkdir(parents=True, exist_ok=True)
	with costs_path(cargo_features).open("w", newline="") as handle:
		writer = csv.writer(handle)
		writer.writerow(Cost._fields)
		writer.writerows(costs)
	return 0


@app.command
def one(feature: Annotated[str, Parameter(choices=tuple(BY_TEMPLATE))]) -> int:
	"""Measure one feature and print its cost, which the report doesn't read."""
	measured((BY_TEMPLATE[feature],))
	return 0


def measured(features: tuple[Feature, ...]) -> tuple[Cost, ...]:
	return tuple(printed(cost(feature, profile)) for feature in features for profile in PROFILES)


def printed(row: Cost) -> Cost:
	print(row, flush=True)
	return row


def costs_path(cargo_features: str) -> Path:
	return FEATURES_DIR / f"{cargo_features}.csv"


def cost(feature: Feature, profile: str) -> Cost:
	"""The feature's fixed flash at N=1 and its per-type flash from N=1 to N=8, both as deltas
	against the reference.
	"""
	fixed, at_eight = (
		flash(feature.template, count, feature.cargo_features, profile)
		- flash(feature.reference, count, feature.cargo_features, profile)
		for count in COUNTS
	)
	return Cost(feature.name, profile, fixed, (at_eight - fixed) / (COUNTS[1] - COUNTS[0]))


@cache
def flash(template: str, count: int, cargo_features: tuple[str, ...], profile: str) -> int:
	"""Flash of a firmware round-tripping `count` types made from `template`. Features that build with
	the same `cargo_features` share their references.
	"""
	return sizes(fixture(fixture_name(template, count), (template,) * count, profile, cargo_features)).flash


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
	return f"feature-{template}-n{count}"


def built(excluded: frozenset[str] = frozenset()) -> tuple[Path, ...]:
	"""The ELFs `cost` built for every feature but the `excluded` templates, and its reference, each
	once, where a run built them.
	"""
	return tuple(
		filter(
			Path.is_file,
			dict.fromkeys(
				elf_path(
					target_dir(feature.cargo_features), GATE_TARGET, profile, fixture_name(template, count)
				)
				for feature in FEATURES
				if feature.template not in excluded
				for template in (feature.template, feature.reference)
				for count in COUNTS
				for profile in PROFILES
			),
		)
	)


def target_dir(cargo_features: tuple[str, ...]) -> Path:
	"""One cargo target dir per set of cargo features, so cbor-static is built once for each."""
	return FEATURES_DIR / cargo_set(cargo_features)


def fixture(name: str, templates: Sequence[str], profile: str, cargo_features: tuple[str, ...] = ()) -> Path:
	"""Builds a firmware whose type `T{i}` comes from `templates[i]`, with `cargo_features` of
	cbor-static; returns its ELF.
	"""
	build(
		write_crate(
			CRATES / "features" / cargo_set(cargo_features) / name,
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
		target_dir(cargo_features),
	)
	return elf_path(target_dir(cargo_features), GATE_TARGET, profile, name)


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
	heapless = { version = "0.9.4", default-features = false }
	"""
	return "\n".join(
		(
			dependency(*cargo_features),
			*(
				str(Dependency(crate, Registry(MANIFEST["dependencies"][crate]["version"])))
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
		for cargo_features in BY_CARGO_SET
		for row in csv.DictReader(costs_path(cargo_features).read_text().splitlines())
	]


if __name__ == "__main__":
	app()
