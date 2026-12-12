"""The toolchains, target directories and seeds that every camas project in the workspace shares.

Read from the workspace's own files once, at import. Every cell builds cbor-static with every
feature but the other toolchain's and the opt-in ones, which change what the crate reports and get
cells of their own. A feature added to cbor-static's manifest fails this until it is placed:

>>> sorted(FEATURES)
['alloc', 'args32', 'definite', 'embedded-io', 'heapless', 'lean-errors', 'nightly', 'serde', 'std']
>>> sorted(FEATURES - ENABLED["stable"]), sorted(FEATURES - ENABLED["nightly"])
(['args32', 'definite', 'lean-errors', 'nightly'], ['args32', 'definite', 'lean-errors'])

The fuzz targets also run with lean-errors, in a build of their own; the serde target is not one,
as it holds the native errors to the serde layer's, which the feature leaves as they are:

>>> set(LEAN_FUZZ_TARGETS) < set(FUZZ_TARGETS), "serde" in LEAN_FUZZ_TARGETS
(True, False)
"""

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
LEAN_ERRORS: Final = "lean-errors"
OPT_IN: Final = frozenset({"args32", "definite", LEAN_ERRORS})
ENABLED: Final = {rust: FEATURES - OPT_IN - (RUSTS.keys() - {rust}) for rust in RUSTS}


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
FUZZ_TARGET_DIR: Final = f"{TARGET_DIR}/fuzz"
FUZZ_SEEDS: Final = f"{FUZZ_TARGET_DIR}/seeds"
FUZZ_CORPUS: Final = f"{FUZZ_TARGET_DIR}/corpus"
CONFORMANCE_HOST: Final = f"{CONFORMANCE} --features '{TOOLCHAIN['stable']['FEATURES']}'"
PROPTEST_RNG_SEED: Final = "PROPTEST_RNG_SEED"
PINNED_SEED: Final = "20261120"
SEED: Final = "SEED"
seeded: Final = partial(Parallel, matrix={SEED: (PINNED_SEED,)}, env={PROPTEST_RNG_SEED: f"{{{SEED}}}"})
nightly_miri: Final = partial(
	Task,
	cwd=ROOT / TOOLCHAIN["nightly"]["DIR"],
	env={
		"CARGO_TARGET_DIR": f"{TARGET_DIR}/miri",
		PROPTEST_RNG_SEED: PINNED_SEED,
		"MIRIFLAGS": f"-Zmiri-env-forward={PROPTEST_RNG_SEED}",
	},
)


class Build(StrEnum):
	"""cbor-static as every other cell builds it, or with the feature lean-errors."""

	DEFAULT = "default"
	LEAN = "lean"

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
