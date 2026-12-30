"""The toolchains, target directories and seeds that every camas project in the workspace shares.

Read from the workspace's own files once, at import. Every cell builds cbor-static with every
feature but the other toolchain's and the opt-in ones, which change what the crate reports and get
cells of their own. A feature added to cbor-static's manifest fails this until it is placed:

>>> sorted(FEATURES)
['alloc', 'embedded-io', 'heapless', 'lean-errors', 'nightly', 'serde', 'std']
>>> sorted(FEATURES - ENABLED["stable"]), sorted(FEATURES - ENABLED["nightly"])
(['lean-errors', 'nightly'], ['lean-errors'])

The fuzz targets also run with lean-errors, in a build of their own; the serde target is not one,
as it holds the native errors to the serde layer's, which the feature leaves as they are:

>>> set(LEAN_FUZZ_TARGETS) < set(FUZZ_TARGETS), "serde" in LEAN_FUZZ_TARGETS
(True, False)
"""

import shlex
import tomllib
from enum import StrEnum
from functools import partial
from pathlib import Path
from typing import Final

from camas import Parallel, Task

from harness.manifests import FuzzManifest

ROOT: Final = Path(__file__).parent.parent
FEATURES: Final = frozenset(tomllib.loads((ROOT / "cbor-static" / "Cargo.toml").read_text())["features"])
RUSTS: Final = {"stable": ".", "nightly": "nightly"}


class Build(StrEnum):
	"""cbor-static as every other cell builds it, or with the feature lean-errors."""

	DEFAULT = "default"
	LEAN = "lean"

	@property
	def opt_in(self) -> frozenset[str]:
		"""The opt-in features only this build turns on.

		>>> sorted(Build.DEFAULT.opt_in), sorted(Build.LEAN.opt_in)
		([], ['lean-errors'])
		"""
		match self:
			case Build.DEFAULT:
				return frozenset()
			case Build.LEAN:
				return frozenset({"lean-errors"})

	@property
	def suffix(self) -> str:
		"""What the build adds to the name of a fuzz task, the daily task that runs it, and its job.

		>>> Build.DEFAULT.suffix, Build.LEAN.suffix
		('', '_lean')
		"""
		match self:
			case Build.DEFAULT:
				return ""
			case Build.LEAN:
				return "_lean"


OPT_IN: Final = frozenset[str]().union(*(build.opt_in for build in Build))


def built_with(
	rust: str, build: Build, manifest: frozenset[str] = FEATURES, opt_in: frozenset[str] = OPT_IN
) -> frozenset[str]:
	"""The features a cell builds cbor-static with. A second opt-in feature stays out of the lean cell:

	>>> sorted(built_with("stable", Build.LEAN, frozenset({"std", "nightly", "lean-errors", "definite"}), frozenset({"lean-errors", "definite"})))
	['lean-errors', 'std']
	"""
	return manifest - opt_in - (RUSTS.keys() - {rust}) | build.opt_in


ENABLED: Final = {rust: built_with(rust, Build.DEFAULT) for rust in RUSTS}


def features(enabled: frozenset[str]) -> str:
	"""Cargo's `--features` value for `enabled`, qualified by package.

	>>> features(frozenset({"std", "alloc"}))
	'cbor-static/alloc cbor-static/std'
	"""
	return " ".join(f"cbor-static/{feature}" for feature in sorted(enabled))


TOOLCHAIN: Final = {
	rust: {"RUST": rust, "DIR": directory, "FEATURES": features(ENABLED[rust])}
	for rust, directory in RUSTS.items()
}
TOOLCHAINS: Final = tuple(TOOLCHAIN.values())
TARGET_DIR: Final = f"{ROOT}/target"
STABLE_HOST: Final = {"CARGO_TARGET_DIR": f"{TARGET_DIR}/stable-host"}
CONFORMANCE: Final = "-p cbor-static-conformance"
FUZZ_TARGETS: Final = tuple(target.name for target in FuzzManifest.read(ROOT).targets)
LEAN_FUZZ_TARGETS: Final = ("direct", "cose")
FUZZ_TARGET_DIRS: Final = {Build.DEFAULT: f"{TARGET_DIR}/fuzz", Build.LEAN: f"{TARGET_DIR}/fuzz-lean"}
FUZZ_CORPORA: Final = {build: f"{directory}/corpus" for build, directory in FUZZ_TARGET_DIRS.items()}
FUZZ_SEEDS: Final = f"{FUZZ_TARGET_DIRS[Build.DEFAULT]}/seeds"
CONFORMANCE_HOST: Final = f"{CONFORMANCE} --features '{TOOLCHAIN['stable']['FEATURES']}'"
PROPTEST_RNG_SEED: Final = "PROPTEST_RNG_SEED"
PINNED_SEED: Final = "20261120"
SEED: Final = "SEED"
seeded: Final = partial(Parallel, matrix={SEED: (PINNED_SEED,)}, env={PROPTEST_RNG_SEED: f"{{{SEED}}}"})
fuzz_fixtures: Final = partial(Task, "uv run python -m harness.fuzz fixtures", cwd=ROOT, mutates=True)
LICENSING: Final = "licenses bans sources"
ADVISORIES: Final = "--hide-inclusion-graph advisories"


def cargo_deny(package: str, checks: str, scope: str = "") -> Task:
	"""cargo-deny's `checks` on the graph rooted at `package`, whose directory holds any license exceptions.

	>>> cargo_deny("fuzz", "licenses", "--exclude-dev").cmd.rpartition("Cargo.toml")[2].removeprefix("'")
	' --locked --exclude-dev check licenses'
	"""
	return Task(
		" ".join(
			(
				"cargo deny --manifest-path",
				shlex.quote(str(ROOT / package / "Cargo.toml")),
				"--locked",
				*((scope,) if scope else ()),
				"check",
				checks,
			)
		)
	)


nightly_miri: Final = partial(
	Task,
	cwd=ROOT / TOOLCHAIN["nightly"]["DIR"],
	env={
		"CARGO_TARGET_DIR": f"{TARGET_DIR}/miri",
		PROPTEST_RNG_SEED: PINNED_SEED,
		"MIRIFLAGS": f"-Zmiri-env-forward={PROPTEST_RNG_SEED}",
	},
)
