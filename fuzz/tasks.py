"""cargo-fuzz targets on the pinned nightly: built, and each one's seeds replayed once, unmutated."""

from typing import Final, NamedTuple

from camas import Claude, Config, Parallel, Sequential, Task

from harness.manifests import RootManifest
from harness.workspace import (
	FUZZ_CORPORA,
	FUZZ_SEEDS,
	FUZZ_TARGET_DIRS,
	FUZZ_TARGETS,
	LEAN_FUZZ_TARGETS,
	LICENSING,
	ROOT,
	TARGET_DIR,
	TOOLCHAIN,
	Build,
	cargo_deny,
	fuzz_fixtures,
)

NIGHTLY = ROOT / TOOLCHAIN["nightly"]["DIR"]
CARGO_FUZZ = f"cargo fuzz {{}} --fuzz-dir {ROOT / 'fuzz'} --debug-assertions"
SEEDS = f"{FUZZ_SEEDS}/{{TARGET}}"
REPRODUCE_HELP = (
	"one target on every input under ARTIFACTS, or with --INPUT=<file or ARTIFACTS/<TARGET>> on those, "
	"such as one the daily run uploaded"
)
FUZZ_HELP = (
	"fuzz one target from its seeds and its corpus past every crash, then minimize the corpus; "
	"fails while ARTIFACTS/<TARGET> holds any input libFuzzer wrote"
)


class Built(NamedTuple):
	build: Build
	cargo_fuzz: str
	targets: tuple[str, ...]

	@property
	def target_dir(self) -> str:
		return FUZZ_TARGET_DIRS[self.build]

	@property
	def env(self) -> dict[str, str]:
		return {"CARGO_TARGET_DIR": self.target_dir}

	@property
	def artifacts(self) -> str:
		return f"{self.target_dir}/artifacts"

	@property
	def corpus(self) -> str:
		return f"{FUZZ_CORPORA[self.build]}/{{TARGET}}"


def replaying(fuzzed: Built, purpose: str) -> Parallel:
	return Parallel(
		Task(f"{fuzzed.cargo_fuzz.format('run')} {{TARGET}} {SEEDS} -- -runs=0", cwd=NIGHTLY, env=fuzzed.env),
		matrix={"TARGET": fuzzed.targets},
		help=purpose,
	)


def reproducing(fuzzed: Built, purpose: str) -> Parallel:
	return Parallel(
		Task(
			f"{fuzzed.cargo_fuzz.format('run')} {{TARGET}} {{INPUT}} -- -runs=0", cwd=NIGHTLY, env=fuzzed.env
		),
		matrix={"TARGET": fuzzed.targets, "INPUT": (fuzzed.artifacts,)},
		help=purpose,
	)


def fuzzing(fuzzed: Built) -> Parallel:
	return Parallel(
		Task(
			f"uv run python -m harness.fuzz seeds {{TARGET}} --artifacts {{ARTIFACTS}}/{{TARGET}} --corpus {fuzzed.corpus}",
			cwd=ROOT,
			mutates=True,
		)
		+ Task(
			f"uv run python -m harness.fuzz budgeted -- {fuzzed.cargo_fuzz.format('run')} {{TARGET}} {fuzzed.corpus} {SEEDS} -- -fork={{FORK}} -max_total_time={{SECONDS}} "
			"-ignore_crashes=1 -ignore_timeouts=1 -ignore_ooms=1 -rss_limit_mb=2048 -artifact_prefix={ARTIFACTS}/{TARGET}/",
			cwd=NIGHTLY,
			env=fuzzed.env,
			mutates=True,
		)
		+ Task(
			f"{fuzzed.cargo_fuzz.format('cmin')} {{TARGET}} {fuzzed.corpus}",
			cwd=NIGHTLY,
			env=fuzzed.env,
			mutates=True,
		)
		+ Task("uv run python -m harness.fuzz findings {ARTIFACTS}/{TARGET}", cwd=ROOT),
		matrix={
			"TARGET": fuzzed.targets,
			"SECONDS": ("60",),
			"FORK": ("1",),
			"ARTIFACTS": (fuzzed.artifacts,),
		},
	)


DEFAULT: Final = Built(Build.DEFAULT, CARGO_FUZZ, FUZZ_TARGETS)
LEAN: Final = Built(
	Build.LEAN,
	f"{CARGO_FUZZ} --features {' '.join(sorted(Build.LEAN.opt_in))}",
	LEAN_FUZZ_TARGETS,
)

fixtures = fuzz_fixtures()
fix = Task("uv run ruff check --fix --exit-zero {paths}", paths="tasks.py", mutates=True) + Task(
	"uv run ruff format {paths}", paths="tasks.py", mutates=True
) | fixtures + Task("cargo fmt", mutates=True)
lints = Task(
	f"cargo clippy --manifest-path {ROOT / 'fuzz' / 'Cargo.toml'} --all-targets -- -D warnings {RootManifest.read(ROOT).workspace.lints.flags()}",
	cwd=NIGHTLY,
	env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/fuzz-clippy"},
)
static = (
	Task("uv run ruff format --check {paths}", paths="tasks.py")
	| Task("uv run ruff check {paths}", paths="tasks.py")
	| Task("uv run mypy tasks.py")
	| Task("cargo fmt --check")
	| Task("uv run python -m harness.fuzz check", cwd=ROOT)
	| cargo_deny("fuzz", LICENSING)
)
check = fixtures + static
test = Task(
	f"cargo test --manifest-path {ROOT / 'fuzz' / 'Cargo.toml'} --lib",
	cwd=NIGHTLY,
	env={"CARGO_TARGET_DIR": f"{TARGET_DIR}/fuzz-test"},
)
build = Task(DEFAULT.cargo_fuzz.format("build"), cwd=NIGHTLY, env=DEFAULT.env)
seeds = Task("uv run python -m harness.fuzz seeds", cwd=ROOT, mutates=True)
replay = replaying(DEFAULT, "each target's seeds, run once each without mutation")
replay_lean = replaying(
	LEAN, "each lean target's seeds, built with lean-errors, run once each without mutation"
)
reproduce = reproducing(DEFAULT, REPRODUCE_HELP)
reproduce_lean = reproducing(LEAN, f"{REPRODUCE_HELP}, built with lean-errors")
fuzz = Sequential(fixtures, build, fuzzing(DEFAULT), help=FUZZ_HELP)
fuzz_lean = Sequential(fixtures, fuzzing(LEAN), help=f"{FUZZ_HELP}; built with lean-errors")
ci = fixtures + (static | lints | test | build) + seeds + (replay | replay_lean)
all = fix + check

_ = Config(default_task=all, github_task=ci, agent=Claude(fix=fix, check=check))
