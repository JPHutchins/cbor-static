"""The Python size harness, its checks, and the measurements it drives."""

from camas import Claude, Config, Parallel, Task, by_suffix

from harness.backends.cbor_static import SLICE_FORMS
from harness.feature_rows import BY_CARGO_SET
from harness.measure import GATE_TARGET, INFORMATIONAL_TARGET, SWEPT
from harness.model import SHAPES

python_changes = by_suffix((".py",))
fix = Task("uv run ruff check --fix --exit-zero {paths}", paths=python_changes, mutates=True) + Task(
	"uv run ruff format {paths}", paths=python_changes, mutates=True
)
check = (
	Task("uv run ruff format --check {paths}", paths=python_changes)
	| Task("uv run ruff check {paths}", paths=python_changes)
	| Task("uv run mypy .")
	| Task("uv run pytest --doctest-modules -q")
)
all = fix + check

sweep = Parallel(
	Task("uv run python -m harness.sweep --backend {BACKEND} --shape {SHAPE}"),
	matrix={"BACKEND": SWEPT[GATE_TARGET], "SHAPE": tuple(SHAPES)},
)
sweep_v6m = Parallel(
	Task(
		f"uv run python -m harness.sweep --backend {{BACKEND}} --shape {{SHAPE}} --target {INFORMATIONAL_TARGET}"
	),
	matrix={"BACKEND": SWEPT[INFORMATIONAL_TARGET], "SHAPE": tuple(SHAPES)},
	help="informational; the size gate reads thumbv7m only",
)
machinery = Task("uv run python -m harness.symbols machinery")
gate = Task("uv run python -m harness.gate")
forms = Task("uv run python -m harness.forms", help="informational: flash by key form against postcard")
labels = Task(
	"uv run python -m harness.labels", help="informational: named labels against generic types with other"
)
direct_sizes = Task(
	"uv run python -m harness.direct_sizes check",
	help="the direct path's flash at every count, held exactly to harness/direct-sizes.toml",
)
direct_sizes_fix = Parallel(
	Task("uv run python -m harness.sweep --backend {BACKEND} --shape {SHAPE}"),
	matrix={"BACKEND": tuple(form.name for form in SLICE_FORMS), "SHAPE": tuple(SHAPES)},
) + Task("uv run python -m harness.direct_sizes fix", mutates=True)
pay_for_what_you_use = Task("uv run python -m harness.symbols fixtures")
unused = Task("uv run python -m harness.unused")
encode_only = Task("uv run python -m harness.encode_only", help="encode-only firmware links no decoder")
panics = Task("uv run python -m harness.banned panics", help="no core::panicking in a cbor-static ELF")
soft_float = Task(
	"uv run python -m harness.banned soft_float", help="no soft-float routine in a cbor-static ELF"
)
formatting = Task("uv run python -m harness.banned formatting", help="the serde layer links no core::fmt")
banned = panics + soft_float + formatting
crosscheck = Task("uv run python -m harness.crosscheck")
ram = Task("uv run python -m harness.ram")
features = Parallel(
	Task("uv run python -m harness.features --cargo-features {CARGO_FEATURES}"),
	matrix={"CARGO_FEATURES": tuple(BY_CARGO_SET)},
	help="each feature's fixture against its reference, thumbv7m, N=1 and 8, a set of cargo features at a time",
)
firmware = sweep | sweep_v6m | features | labels
size_gate = (
	(firmware | crosscheck | pay_for_what_you_use | ram | encode_only)
	+ machinery
	+ gate
	+ unused
	+ forms
	+ banned
	+ direct_sizes
)
feature_costs = firmware + machinery + gate + Task("uv run python -m harness.feature_costs") + banned
daily_render = Task(
	"uv run python -m harness.daily render",
	help="the daily workflow's summaries and issue body, rendered from a sample",
)
ci = (
	check
	| crosscheck
	| pay_for_what_you_use
	| encode_only
	| firmware + machinery + gate + direct_sizes + unused + forms
) + banned

_ = Config(default_task=all, github_task=ci, agent=Claude(fix=fix, check=check))
