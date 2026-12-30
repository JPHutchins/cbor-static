"""Every check for cbor-static, local and CI."""

import os
import shlex
import sys
import tomllib

from camas import Claude, Config, Parallel, Project, Task, by_glob

from harness.workspace import (
	ADVISORIES,
	CONFORMANCE_HOST,
	ENABLED,
	FUZZ_TARGETS,
	LEAN_FUZZ_TARGETS,
	LICENSING,
	ROOT,
	SEED,
	STABLE_HOST,
	TARGET_DIR,
	TOOLCHAIN,
	TOOLCHAINS,
	Build,
	built_with,
	cargo_deny,
	features,
	fuzz_fixtures,
	nightly_miri,
	seeded,
)

if "CBOR_STATIC_DEV_SHELL" not in os.environ and not any(
	arg.startswith("--github-matrix") for arg in sys.argv
):
	sys.exit("cbor-static: run camas inside the dev shell, e.g. `nix develop -c camas <task>`")

TRIPLES = tuple(tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["targets"])
BARE_TOOLCHAINS = tuple(
	{**toolchain, "FEATURES": features(ENABLED[toolchain["RUST"]] - {"std"})} for toolchain in TOOLCHAINS
)
MIRI_SHARDS = tuple(str(shard) for shard in range(1, 5))
MIRI_PACKAGE = f"-p cbor-static --features '{TOOLCHAIN['nightly']['FEATURES']}'"
LEAN_FEATURES = features(built_with("stable", Build.LEAN))


conformance = Project("cbor-static-conformance")
fuzz = Project("fuzz")
harness = Project("harness")
stack = Project("harness/stack")

rust_fmt = Task("cargo fmt --all", mutates=True)
PYTHON = ("tasks.py", "nix")
python_changes = by_glob(("tasks.py", "nix/**/*.py"), default=PYTHON)
tasks_fix = Task("uv run ruff check --fix --exit-zero {paths}", paths=python_changes, mutates=True) + Task(
	"uv run ruff format {paths}", paths=python_changes, mutates=True
)
tasks_check = (
	Task("uv run ruff format --check {paths}", paths=python_changes)
	| Task("uv run ruff check {paths}", paths=python_changes)
	| Task(f"uv run mypy {' '.join(PYTHON)}")
	| Task("uv run pytest --doctest-modules -q nix")
)
rust_fmt_check = Task("cargo fmt --all --check")
nix_fmt = Task("treefmt", mutates=True)
nix_fmt_check = Task("treefmt --ci")
flake = Task("nix flake check")
clippy = Parallel(
	Task(
		"cargo clippy --workspace --all-targets --features '{FEATURES}' -- -D warnings",
		cwd="{DIR}",
		env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/{{RUST}}-clippy"},
	),
	variants=TOOLCHAINS,
)
unit = seeded(
	Task(
		f"cargo test --workspace --exclude cbor-static-conformance --features '{TOOLCHAIN['stable']['FEATURES']}'",
		env=STABLE_HOST,
	),
)
usize16 = seeded(
	Task(
		"cargo test -p cbor-static --features '{FEATURES}'",
		env={
			"CARGO_TARGET_DIR": f"{TARGET_DIR}/usize16-{{BUILD}}-host",
			"RUSTFLAGS": "--cfg cbor_static_usize16 -D warnings",
		},
	),
	variants=(
		{"BUILD": "bare", "FEATURES": ""},
		{"BUILD": "featured", "FEATURES": TOOLCHAIN["stable"]["FEATURES"]},
	),
	help="wire lengths capped at u16::MAX, as on a 16-bit target; also the no-feature build, warnings denied",
)
serde_bare = seeded(
	Task(
		"cargo test -p cbor-static --features serde",
		env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/serde-host", "RUSTFLAGS": "-D warnings"},
	),
	help="the serde layer without alloc, which refuses strings in chunks it would assemble with it",
)
oneshot = seeded(
	Task(
		f"cargo test -p cbor-static --features '{TOOLCHAIN['stable']['FEATURES']}' --test oneshot --test sizes --test direct",
		env={
			"CARGO_TARGET_DIR": f"{TARGET_DIR}/oneshot-host",
			"RUSTFLAGS": "--cfg cbor_static_oneshot -D warnings",
		},
	),
	help="the one-shot engine build, on whole input",
)
lean_tests = seeded(
	Task(
		f"cargo test -p cbor-static --features '{LEAN_FEATURES}' {{TESTS}}",
		env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/lean-{{BUILD}}-host", "RUSTFLAGS": "{CFG} -D warnings"},
	),
	variants=(
		{"BUILD": "stable", "TESTS": "", "CFG": ""},
		{"BUILD": "oneshot", "TESTS": "--test direct", "CFG": "--cfg cbor_static_oneshot"},
		{"BUILD": "usize16", "TESTS": "--test direct", "CFG": "--cfg cbor_static_usize16"},
	),
	help="lean-errors: every test, and the direct path's equivalence corpus under one-shot and 16-bit lengths",
)
lean = lean_tests | Task(
	f"cargo clippy -p cbor-static --all-targets --features '{LEAN_FEATURES}' -- -D warnings",
	env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/lean-clippy"},
)
test = seeded(
	Task(
		"cargo test --workspace --exclude cbor-static-conformance --features '{FEATURES}'",
		cwd="{DIR}",
		env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/{{RUST}}-host"},
	),
	variants=TOOLCHAINS,
)
build = Parallel(
	Task(
		"cargo build -p cbor-static --release --target {TRIPLE} --features '{FEATURES}'",
		cwd="{DIR}",
		env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/{{RUST}}-{{TRIPLE}}"},
	),
	variants=BARE_TOOLCHAINS,
	matrix={"TRIPLE": TRIPLES},
)
miri = Parallel(
	nightly_miri(
		f"cargo miri nextest run {MIRI_PACKAGE} --no-fail-fast --partition slice:{{SHARD}}/{len(MIRI_SHARDS)}"
	),
	matrix={"SHARD": MIRI_SHARDS},
)
miri_doc = nightly_miri(f"cargo miri test {MIRI_PACKAGE} --doc", help="nextest runs no doctests")
miri_32_bit = nightly_miri(
	f"cargo miri test {MIRI_PACKAGE} --target i686-unknown-linux-gnu --test widest_limit",
	help="heads that declare more than a 32-bit target can address",
)
differential_generated = Task(
	"uv run python -m harness.differential",
	help="ciborium, minicbor and cbor2 against the generated messages, and ciborium's serde bytes",
)
DIFFERENTIAL_DATA_MODEL = f"cargo test {CONFORMANCE_HOST} --test differential"
differential = (
	seeded(
		Task(DIFFERENTIAL_DATA_MODEL, env=STABLE_HOST),
		help="generated CBOR through ciborium, minicbor and cbor2, as Tokens reads it",
	)
	| differential_generated
)
DAILY_CASES = "2000000"
differential_wide = (
	seeded(
		Task(DIFFERENTIAL_DATA_MODEL, env={**STABLE_HOST, "PROPTEST_CASES": DAILY_CASES}),
		help=f"the differential oracles on {DAILY_CASES} generated items",
	)
	| Task(f"cargo test {CONFORMANCE_HOST} --tests -- differential::", env=STABLE_HOST)
	| differential_generated
)
licenses = (
	cargo_deny("cbor-static", LICENSING, "--exclude-dev")
	| cargo_deny("cbor-static-conformance", LICENSING, "--workspace")
	| Task("reuse lint")
	| Task("uv run python -m harness.packaged")
)
advisories = cargo_deny("cbor-static-conformance", ADVISORIES, "--workspace") | fuzz_fixtures() + cargo_deny(
	"fuzz", ADVISORIES
)
docs = Task(
	"cargo doc --no-deps --document-private-items -p cbor-static -p cbor-static-codegen -p cbor-static-derive "
	f"--features '{TOOLCHAIN['stable']['FEATURES']}'",
	env={**STABLE_HOST, "RUSTDOCFLAGS": "-D warnings"},
	help="the docs, private items' too, build without a warning",
)
spec_refs = Task(
	"uv run python -m harness.spec_refs",
	help="no source cites a requirement, decision or question ID of the tracker",
)
fix = rust_fmt | tasks_fix | nix_fmt | harness | conformance | fuzz
check = (
	rust_fmt_check
	| nix_fmt_check
	| clippy
	| unit
	| usize16
	| serde_bare
	| oneshot
	| lean
	| tasks_check
	| harness
	| conformance
	| fuzz
	| differential_generated
	| licenses
	| docs
	| spec_refs
)
f32 = seeded(
	Task(
		"cargo test --release -p cbor-static --test floats -- --ignored",
		env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/release-host"},
	),
	help="all 2^32 binary32 patterns",
)
diagnostics = seeded(
	Task(
		f"cargo test -p cbor-static --features '{TOOLCHAIN['stable']['FEATURES']}' --test diagnostics -- --ignored",
		env=STABLE_HOST,
	),
	help="derive diagnostics under trybuild, whose expected stderr is the pinned stable rustc's",
)
lines = Task(
	f"uv run python -m harness.lines --out {shlex.quote(f'{TARGET_DIR}/lines')}",
	mutates=True,
	help="code, comment, doctest, test and Kani lines per crate module, and of the other areas",
)
properties = test | usize16 | serde_bare | oneshot | lean_tests
kani = Task("cargo kani -p cbor-static --features heapless", env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/kani"})
ci_jobs = (check - unit) | test | build | miri_doc | miri_32_bit | f32 | diagnostics | kani | flake | stack
ci = ci_jobs | miri
daily_properties = Task(
	f"uv run python -m harness.daily seeded properties --axis {SEED} --out {shlex.quote(f'{TARGET_DIR}/daily')}",
	mutates=True,
	help="the property suites on a fresh seed, reported for the daily workflow",
)
daily_differential = Task(
	f"uv run python -m harness.daily seeded differential_wide --axis {SEED} --out {shlex.quote(f'{TARGET_DIR}/daily')}",
	mutates=True,
	help="the differential oracles on a fresh seed and many more items, reported for the daily workflow",
)
daily_advisories = Task(
	f"uv run python -m harness.daily unseeded advisories --out {shlex.quote(f'{TARGET_DIR}/daily')}",
	mutates=True,
	help="RustSec's advisories, which change without a commit, reported for the daily workflow",
)
DAILY_FUZZ_SECONDS = 900
RUNNER_CPUS = 4


def daily_fuzzing(build: Build, targets: tuple[str, ...], fuzzed: str) -> Parallel:
	return Parallel(
		Task(
			f"uv run python -m harness.daily fuzz {{TARGET}} --build {build} --seconds {DAILY_FUZZ_SECONDS} "
			f"--fork {RUNNER_CPUS} --out {shlex.quote(f'{TARGET_DIR}/daily')}",
			mutates=True,
		),
		matrix={"TARGET": targets},
		help=f"{fuzzed} for {DAILY_FUZZ_SECONDS} s on a GitHub runner's {RUNNER_CPUS} CPUs, reported for the daily workflow",
	)


daily_fuzz = daily_fuzzing(Build.DEFAULT, FUZZ_TARGETS, "each fuzz target")
daily_fuzz_lean = daily_fuzzing(
	Build.LEAN,
	LEAN_FUZZ_TARGETS,
	f"the fuzz targets {' and '.join(LEAN_FUZZ_TARGETS)}, built with lean-errors,",
)
daily_jobs = daily_properties | daily_differential | daily_advisories
all = fix + check

_ = Config(default_task=all, github_task=ci, agent=Claude(fix=fix, check=check))
