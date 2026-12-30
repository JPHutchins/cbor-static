"""Symbols no cbor-static ELF the harness builds may link: ``core::panicking`` and
compiler-builtins floating-point routines; nor may the serde layer's link
``core::fmt``, except its text through serde's ``collect_str``, which formats with ``core::fmt`` by design.
The serde layer's ``alloc`` firmware may link exactly alloc's error panic, where serde's own ``Vec``
growth ends, as the BTreeMap feature templates may.

Every ELF read must show engine machinery, or the slice calls' own code for a type they cover,
so a broken symbol reader cannot pass, and each rule's
control firmware must link a banned symbol, so a build that hides them cannot pass either.
"""

import re
import sys
from typing import TYPE_CHECKING, Final, NamedTuple

from harness import labels, markdown
from harness.backends.cbor_static import DIRECT_FORMS, FORMS, VARIANTS
from harness.backends.cbor_static_serde import CBOR_STATIC_SERDE
from harness.feature_rows import BY_TEMPLATE
from harness.features import declared, fixture_name
from harness.features import fixture as feature_fixture
from harness.markdown import Align, Column
from harness.measure import (
	CRATES,
	GATE_TARGET,
	HARNESS,
	INFORMATIONAL_TARGET,
	PROFILES,
	build,
	elf_label,
	elf_path,
	swept,
	write_crate,
)
from harness.symbols import FIXTURES, MACHINERY, fixture, matched, names
from harness.templates import render
from harness.unused import (
	SERDE_ALLOCATING,
	allocating,
	control,
	serde,
	serde_allocating,
	serde_strict,
	serde_text,
	tokens,
)

if TYPE_CHECKING:
	from collections.abc import Callable, Mapping, Sequence
	from pathlib import Path

SERDE: Final = "serde layer"
SERDE_TEXT: Final = "serde layer's collect_str text"
SERDE_MACHINERY: Final = (
	"<cbor_static::serde::ser::Serializer>::put",
	"<cbor_static::serde::de::Deserializer>::open_map",
)
DIRECT: Final = "the slice calls"
DIRECT_MACHINERY: Final = ("<cbor_static::direct::",)
SOFT_FLOAT: Final = re.compile(r"__aeabi_(?:[fdh]|c[fd]|u?[il]2[fd])\w*|__[a-z]+[sdh]f[a-z0-9]*")


class Rule(NamedTuple):
	"""Banned symbols, the report that names them, the control firmwares that must link
	them, the feature templates exempt from it, each of which must link alloc's error panic,
	the groups of ELFs it reads, every group when empty, and the firmwares that must link exactly
	the banned symbols named for them.
	"""

	what: str
	banned: Callable[[str], bool]
	report: str
	controls: tuple[str, ...]
	targets: tuple[str, ...]
	exempt: Mapping[str, tuple[str, ...]] = {}
	within: tuple[str, ...] = ()
	tolerated: Mapping[str, frozenset[str]] = {}

	@property
	def excluded(self) -> frozenset[str]:
		"""
		>>> sorted(RULES["panics"].excluded), RULES["soft_float"].excluded
		(['btree_map', 'btree_map_decode', 'btree_max_len', 'btree_min_len'], frozenset())
		"""
		return frozenset(template for templates in self.exempt.values() for template in templates)

	def reads(self, groups: Mapping[str, tuple[Path, ...]]) -> dict[str, tuple[Path, ...]]:
		"""
		>>> [sorted(RULES[name].reads({"gate": (), SERDE: ()})) for name in ("panics", "formatting")]
		[['gate', 'serde layer'], ['serde layer']]
		"""
		return {name: elfs for name, elfs in groups.items() if not self.within or name in self.within}


def panicking(symbol: str) -> bool:
	"""
	>>> panicking("core::panicking::panic_bounds_check"), panicking("cbor_static::engine::decode::feed")
	(True, False)
	"""
	return "core::panicking" in symbol


def soft_float(symbol: str) -> bool:
	"""
	>>> [soft_float(s) for s in ("__aeabi_dmul", "__aeabi_ui2d", "__aeabi_cdcmple", "__aeabi_h2f")]
	[True, True, True, True]
	>>> [soft_float(s) for s in ("compiler_builtins::float::mul::__muldf3", "__extendsfdf2", "__fixdfsi")]
	[True, True, True]
	>>> [soft_float(s) for s in ("__aeabi_uidiv", "__aeabi_ldivmod", "__aeabi_memclr8", "__udivmoddi4")]
	[False, False, False, False]
	>>> soft_float("cbor_static::wire::float::shortest")
	False
	"""
	return bool(SOFT_FLOAT.fullmatch(symbol.rsplit("::", 1)[-1])) or "compiler_builtins::float::" in symbol


def formatting(symbol: str) -> bool:
	"""
	>>> formatting("core::fmt::write"), formatting("<u32 as core::fmt::Display>::fmt"), formatting("cbor_static::serde::ser::Serializer::put")
	(True, True, False)
	"""
	return "core::fmt" in symbol


EXEMPT_FROM_PANICS: Final = {"BTreeMap": ("btree_map", "btree_map_decode", "btree_max_len", "btree_min_len")}
ALLOC_ERROR_PANIC: Final = "core::panicking::panic_nounwind_fmt"

RULES: Final = {
	"panics": Rule(
		"`core::panicking` symbols",
		panicking,
		"panicking",
		("panicking", "alloc_panicking"),
		(GATE_TARGET,),
		EXEMPT_FROM_PANICS,
		tolerated={SERDE_ALLOCATING: frozenset({ALLOC_ERROR_PANIC})},
	),
	"soft_float": Rule(
		"soft-float routines",
		soft_float,
		"soft_float",
		("soft_float",),
		(GATE_TARGET, INFORMATIONAL_TARGET),
	),
	"formatting": Rule(
		"`core::fmt` symbols",
		formatting,
		"formatting",
		("formatting",),
		(GATE_TARGET,),
		within=(SERDE,),
	),
}


class Checked(NamedTuple):
	"""What a rule found in the ELFs it read, and in its controls and the firmwares it exempts or
	tolerates.
	"""

	what: str
	read: int
	linked: Sequence[str]
	blind: Sequence[str]
	inlined: Sequence[str]
	controls: Mapping[str, Sequence[str]]
	tolerated: Mapping[str, tuple[frozenset[str], Sequence[str]]]
	exempt: Mapping[str, Sequence[str]]

	def table(self) -> str:
		"""
		>>> print(Checked("x", 9, (), (), (), {"c": ["p"]}, {"t": (frozenset({"p"}), ["p"])}, {"e": [ALLOC_ERROR_PANIC]}).table())
		| check | result |
		|---|---|
		| x in the 9 ELFs above | none ✅ |
		| engine machinery found in each (reader control) | all ✅ |
		| the slice calls' own code found in each of theirs (reader control) | all ✅ |
		| x in the control c | p |
		| x in t, which must link exactly `p` | p |
		| x in exempt e, which must link `core::panicking::panic_nounwind_fmt`, where `handle_alloc_error` ends | core::panicking::panic_nounwind_fmt |
		>>> print(Checked("x", 9, ["a: p"], ["b"], ["c", "d"], {"c": []}, {"t": (frozenset({"p", "q"}), ["p"]), "u": (frozenset({"p"}), ["p", "r"]), "v": (frozenset({"p"}), [])}, {"e": []}).table())
		| check | result |
		|---|---|
		| x in the 9 ELFs above | a: p |
		| engine machinery found in each (reader control) | missing in b |
		| the slice calls' own code found in each of theirs (reader control) | no direct-path code out of line (inlining change?) in c, d |
		| x in the control c | none ❌ |
		| x in t, which must link exactly `p`, `q` | p ❌ |
		| x in u, which must link exactly `p` | p, r ❌ |
		| x in v, which must link exactly `p` | missing ❌ |
		| x in exempt e, which must link `core::panicking::panic_nounwind_fmt`, where `handle_alloc_error` ends | missing ❌ |
		"""
		return markdown.table(
			(Column("check"), Column("result")),
			(
				(f"{self.what} in the {self.read} ELFs above", ", ".join(self.linked) or "none ✅"),
				(
					"engine machinery found in each (reader control)",
					"missing in " + ", ".join(self.blind) if self.blind else "all ✅",
				),
				(
					"the slice calls' own code found in each of theirs (reader control)",
					"no direct-path code out of line (inlining change?) in " + ", ".join(self.inlined)
					if self.inlined
					else "all ✅",
				),
				*(
					(f"{self.what} in the control {name}", ", ".join(found) or "none ❌")
					for name, found in self.controls.items()
				),
				*(
					(
						f"{self.what} in {label}, which must link exactly `{'`, `'.join(sorted(required))}`",
						", ".join(found) + ("" if required == set(found) else " ❌")
						if found
						else "missing ❌",
					)
					for label, (required, found) in self.tolerated.items()
				),
				*(
					(
						f"{self.what} in exempt {name}, which must link `{ALLOC_ERROR_PANIC}`, where `handle_alloc_error` ends",
						", ".join(found) if ALLOC_ERROR_PANIC in found else "missing ❌",
					)
					for name, found in self.exempt.items()
				),
			),
		)


def counted(groups: Mapping[str, int]) -> str:
	"""
	>>> print(counted({"gate": 72, "x": 0}))
	| ELFs | count |
	|---|---:|
	| gate | 72 |
	| x | 0 |
	"""
	return markdown.table(
		(Column("ELFs"), Column("count", Align.NUMBER)),
		((group, str(count)) for group, count in groups.items()),
	)


def main(rule: Rule) -> int:
	prebuilt = rule.reads(
		{
			"gate": swept(VARIANTS, rule.targets),
			"key forms": swept(tuple(form for form in FORMS if form not in DIRECT_FORMS), rule.targets),
			DIRECT: swept(DIRECT_FORMS, rule.targets),
			"feature cost fixtures": declared(rule.excluded),
			"named labels": labels.declared(),
			SERDE: swept((CBOR_STATIC_SERDE,), rule.targets),
		}
	)
	refuse_missing(tuple(elf for elfs in prebuilt.values() for elf in elfs))
	groups = prebuilt | rule.reads(
		{
			"scalar and number fixtures": tuple(
				fixture(name, target) for name in FIXTURES for target in rule.targets
			),
			"positive controls": (
				control(nightly=False, excluded=rule.excluded),
				control(nightly=True, excluded=rule.excluded),
			),
			"token control": (tokens(),),
			"alloc control": (allocating(),),
			SERDE: (
				*prebuilt.get(SERDE, ()),
				*(
					firmware(profile)
					for firmware in (serde, serde_strict, serde_allocating)
					for profile in PROFILES
				),
			),
			SERDE_TEXT: tuple(serde_text(profile) for profile in PROFILES),
		}
	)
	machinery = {
		elf: {SERDE: SERDE_MACHINERY, SERDE_TEXT: SERDE_MACHINERY, DIRECT: DIRECT_MACHINERY}.get(
			name, MACHINERY
		)
		for name, elfs in groups.items()
		for elf in elfs
	}
	read = {elf: names(elf) for elfs in groups.values() for elf in elfs}
	linked = sorted(
		f"{elf_label(elf)}: {symbol}"
		for elf, found in read.items()
		for symbol in found
		if rule.banned(symbol) and symbol not in rule.tolerated.get(elf.name, frozenset())
	)
	tolerated = {
		elf_label(elf): (rule.tolerated[elf.name], sorted(filter(rule.banned, found)))
		for elf, found in read.items()
		if elf.name in rule.tolerated
	}
	unmatched = {elf for elf, found in read.items() if not matched(found, machinery[elf])}
	blind = sorted(elf_label(elf) for elf in unmatched - set(groups.get(DIRECT, ())))
	inlined = sorted(elf_label(elf) for elf in unmatched & set(groups.get(DIRECT, ())))
	controls = {
		f"{target}/{elf_label(elf)}": sorted(filter(rule.banned, names(elf)))
		for target in rule.targets
		for control in rule.controls
		for elf in controls_of(control, target)
	}
	exempt = {
		f"{name}: {elf_label(elf)}": sorted(filter(rule.banned, names(elf)))
		for name, templates in rule.exempt.items()
		for template in templates
		for elf in exempt_elfs(template)
	}
	passed = (
		all(groups.values())
		and not linked
		and not blind
		and not inlined
		and all(controls.values())
		and all(ALLOC_ERROR_PANIC in found for found in exempt.values())
		and all(required <= set(found) for required, found in tolerated.values())
	)
	text = "\n".join(
		(
			f"## No {rule.what}: {'PASS' if passed else 'FAIL'}",
			"",
			counted({group: len(elfs) for group, elfs in groups.items()}),
			"",
			Checked(rule.what, len(read), linked, blind, inlined, controls, tolerated, exempt).table(),
		)
	)
	(HARNESS / f"{rule.report}.md").write_text(text + "\n")
	print(text)
	return 0 if passed else 1


def refuse_missing(elfs: Sequence[Path]) -> None:
	"""
	>>> refuse_missing((HARNESS.parents[1] / "Cargo.toml",))
	>>> refuse_missing((HARNESS.parents[1] / "Cargo.toml", HARNESS / "features" / "no-such-elf"))
	Traceback (most recent call last):
	SystemExit: banned: 1 of the 2 ELFs to read are missing, such as features/no-such-elf: build them with `camas harness.firmware`

	Raises:
		SystemExit: a declared ELF was never built.
	"""
	if missing := tuple(elf for elf in elfs if not elf.is_file()):
		raise SystemExit(
			f"banned: {len(missing)} of the {len(elfs)} ELFs to read are missing, such as {missing[0].relative_to(HARNESS)}: "
			"build them with `camas harness.firmware`"
		)


def exempt_elfs(template: str) -> tuple[Path, ...]:
	"""An exempt feature's one-type fixture at every profile."""
	feature = BY_TEMPLATE[template]
	return tuple(
		feature_fixture(fixture_name(template, 1), (template,), profile, feature.cargo_features)
		for profile in PROFILES
	)


def controls_of(control: str, target: str) -> tuple[Path, ...]:
	"""Builds a rule's control firmware at every profile for `target`."""
	name = f"{control.replace('_', '-')}-control"
	crate = write_crate(
		CRATES / name,
		{
			"Cargo.toml": render("Cargo.toml", name=name, dependencies=""),
			"src/main.rs": render(f"{control}.rs", allocator=render("allocator.rs")),
		},
	)
	for profile in PROFILES:
		build(crate, target, profile, (), HARNESS / name)
	return tuple(elf_path(HARNESS / name, target, profile, name) for profile in PROFILES)


if __name__ == "__main__":
	sys.exit(main(RULES[sys.argv[1]]))
