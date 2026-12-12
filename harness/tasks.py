"""The Python size harness, its checks, and the Phase 0 and R-009 measurements it drives."""

from camas import Claude, Config, Parallel, Task

from harness.backends import BACKENDS
from harness.backends.cbor_static import CBOR_STATIC, SLICE_FORMS
from harness.backends.minicbor import MINICBOR_HAND_TEXTKEYS
from harness.feature_rows import BY_TEMPLATE
from harness.model import SHAPES

fix = Task("uv run ruff check --fix --exit-zero {paths}", paths=".", mutates=True) + Task(
	"uv run ruff format {paths}", paths=".", mutates=True
)
check = (
	Task("uv run ruff format --check {paths}", paths=".")
	| Task("uv run ruff check {paths}", paths=".")
	| Task("uv run mypy .")
	| Task("uv run pytest --doctest-modules -q")
)
all = fix + check

sweep = Parallel(
	Task("uv run python -m harness.sweep --backend {BACKEND} --shape {SHAPE}"),
	matrix={"BACKEND": tuple(BACKENDS), "SHAPE": tuple(SHAPES)},
)
sweep_v6m = Parallel(
	Task("uv run python -m harness.sweep --backend {BACKEND} --shape {SHAPE} --target thumbv6m-none-eabi"),
	matrix={"BACKEND": (CBOR_STATIC.name, MINICBOR_HAND_TEXTKEYS.name), "SHAPE": tuple(SHAPES)},
	help="informational (R-007); D-06 gates thumbv7m only",
)
probe = Parallel(
	Task("uv run python -m harness.sweep --backend {BACKEND} --shape {SHAPE} --counts 1 2 4"),
	matrix={
		"BACKEND": tuple(
			name
			for name in BACKENDS
			if "-ko-" in name
			or "-way" in name
			or name.split("-")[-1] in ("decode", "encode")
			or name.endswith(("decode-lean", "encode-lean"))
		),
		"SHAPE": tuple(SHAPES),
	},
	help="spike only: the 4.4h knock-outs and one-way forms at N=1, 2 and 4",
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
size_gate = sweep + machinery + gate + direct_sizes
pay_for_what_you_use = Task("uv run python -m harness.symbols fixtures")
unused = Task("uv run python -m harness.unused")
encode_only = Task(
	"uv run python -m harness.encode_only", help="R-121: encode-only firmware links no decoder"
)
panics = Task("uv run python -m harness.banned panics", help="R-132: no core::panicking in a cbor-static ELF")
soft_float = Task("uv run python -m harness.banned soft_float", help="R-135: no soft-float routine either")
formatting = Task(
	"uv run python -m harness.banned formatting", help="D-23: the serde layer links no core::fmt"
)
banned = panics + soft_float + formatting
crosscheck = Task("uv run python -m harness.crosscheck")
ram = Task("uv run python -m harness.ram")
phase0 = (
	(sweep | sweep_v6m | crosscheck | pay_for_what_you_use | ram | encode_only | labels)
	+ machinery
	+ gate
	+ unused
	+ forms
	+ banned
)
features = Parallel(
	Task("uv run python -m harness.features --feature {FEATURE}"),
	matrix={"FEATURE": tuple(BY_TEMPLATE)},
	help="R-009: each feature's fixture against its reference, thumbv7m, N=1 and 8",
)
r009 = (sweep | features | labels) + machinery + gate + Task("uv run python -m harness.r009") + banned
daily_render = Task(
	"uv run python -m harness.daily render",
	help="Q18: the daily workflow's summaries and issue body, rendered from a sample",
)
ci = (check | crosscheck | pay_for_what_you_use | encode_only | labels | size_gate + unused + forms) + banned

_ = Config(default_task=all, github_task=ci, agent=Claude(fix=fix, check=check))
