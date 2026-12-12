"""cbor-static under test: default glue enums (gated), repr tables, the one-shot engine and the key
forms, streamed and through the slice calls, and those calls built with lean-errors (informational).
"""

from functools import partial
from itertools import combinations, islice, permutations
from typing import TYPE_CHECKING, Final

from harness.backends.backend import ROOT, Backend, no_impls, path_dependency
from harness.model import EnumDef, Field, FieldKind, KeyForm, Message
from harness.templates import render

if TYPE_CHECKING:
	from collections.abc import Callable, Iterable

DERIVE: Final = "#[derive(cbor_static::Cbor)]"
ROUNDTRIP: Final = "roundtrip"
SLICES: Final = "roundtrip_slice"
DENY: Final = "\n#[cbor(deny_unknown_fields)]"
STREAMING: Final = "\n#[cbor(streaming)]"
ONE_BYTE_HEADS: Final = range(24)


def backend(
	name: str,
	*,
	repr_attr: str = "",
	rustflags: tuple[str, ...] = (),
	form: KeyForm = KeyForm.TEXT,
	decoding: str = ROUNDTRIP,
	unknown_fields: str = "",
) -> Backend:
	return Backend(
		name=name,
		dependencies=dependency,
		prelude=render("cbor_static_prelude.rs"),
		struct_attrs=DERIVE + struct_form(form) + unknown_fields,
		field_attrs=field_attrs(form),
		enum_def=enum_def(repr_attr, form),
		impls=no_impls,
		roundtrip=lambda msg: roundtrip(msg, decoding),
		rustflags=rustflags,
		form=form,
	)


def dependency(*features: str) -> str:
	return path_dependency("cbor-static", ROOT / "cbor-static", features)


def struct_form(form: KeyForm) -> str:
	r"""
	>>> struct_form(KeyForm.TEXT), struct_form(KeyForm.INTEGER), struct_form(KeyForm.ARRAY)
	('', '', '\n#[cbor(array)]')
	"""
	match form:
		case KeyForm.TEXT | KeyForm.INTEGER:
			return ""
		case KeyForm.ARRAY:
			return "\n#[cbor(array)]"


def field_attrs(form: KeyForm) -> Callable[[Field, int], str]:
	match form:
		case KeyForm.TEXT:
			return text_field_attrs
		case KeyForm.INTEGER:
			return integer_field_attrs
		case KeyForm.ARRAY:
			return lambda _field, _position: ""


def integer_field_attrs(field: Field, position: int) -> str:
	"""
	>>> integer_field_attrs(Field("err", FieldKind.OPT_U32), 2)
	'#[cbor(key = 2, default, skip_serializing_if = "Option::is_none")] '
	>>> integer_field_attrs(Field("off", FieldKind.U32), 0)
	'#[cbor(key = 0)] '
	"""
	match field.kind:
		case FieldKind.OPT_U32:
			return f'#[cbor(key = {position}, default, skip_serializing_if = "Option::is_none")] '
		case (
			FieldKind.U32
			| FieldKind.U64
			| FieldKind.I32
			| FieldKind.BOOL
			| FieldKind.STR
			| FieldKind.BYTES
			| FieldKind.NESTED
			| FieldKind.ENUM
		):
			return f"#[cbor(key = {position})] "


def text_field_attrs(field: Field, _position: int) -> str:
	match field.kind:
		case FieldKind.OPT_U32:
			return f'#[serde(rename = "{field.key}", default, skip_serializing_if = "Option::is_none")] '
		case (
			FieldKind.U32
			| FieldKind.U64
			| FieldKind.I32
			| FieldKind.BOOL
			| FieldKind.STR
			| FieldKind.BYTES
			| FieldKind.NESTED
			| FieldKind.ENUM
		):
			return f'#[serde(rename = "{field.key}")] '


def enum_def(repr_attr: str, form: KeyForm) -> Callable[[EnumDef], str]:
	"""
	>>> print(enum_def("", KeyForm.TEXT)(EnumDef("K", 1)), end="")
	#[derive(cbor_static::Cbor)]
	pub enum K { A, B(u32), C { x: u32, y: bool } }
	>>> print(enum_def("", KeyForm.ARRAY)(EnumDef("K", 1)), end="")
	#[derive(cbor_static::Cbor)]
	#[cbor(index)]
	pub enum K { A, B(u32), C(u32, bool) }
	>>> print(enum_def("", KeyForm.INTEGER)(EnumDef("K", 1)), end="")
	#[derive(cbor_static::Cbor)]
	#[repr(u8)]
	#[cbor(index)]
	pub enum K { A = 0, B(u32) = 1, C { #[cbor(key = 0)] x: u32, #[cbor(key = 2)] y: bool } = 3 }
	"""
	return lambda enum: (
		f"{DERIVE}{repr_attr}{enum_form(form)}\npub enum {enum.name} {{ {variants(form, enum.position)} }}\n"
	)


def enum_form(form: KeyForm) -> str:
	match form:
		case KeyForm.TEXT:
			return ""
		case KeyForm.INTEGER:
			return "\n#[repr(u8)]\n#[cbor(index)]"
		case KeyForm.ARRAY:
			return "\n#[cbor(index)]"


def variants(form: KeyForm, position: int) -> str:
	"""An integer-key enum takes the ``position``-th discriminants and keys, so no two of the
	fixture's enums are alike, for LLVM to fold into one copy, on the direct path or the engine.

	>>> from harness.generate import messages
	>>> rich = [variants(KeyForm.INTEGER, e.position) for m in messages(32, "rich") for e in m.enums]
	>>> len(rich), len(set(rich))
	(15, 15)
	"""
	match form:
		case KeyForm.TEXT:
			return "A, B(u32), C { x: u32, y: bool }"
		case KeyForm.INTEGER:
			a, b, c = nth(combinations(ONE_BYTE_HEADS, 3), position)
			x, y = nth(permutations(ONE_BYTE_HEADS, 2), position)
			return (
				f"A = {a}, B(u32) = {b}, C {{ #[cbor(key = {x})] x: u32, #[cbor(key = {y})] y: bool }} = {c}"
			)
		case KeyForm.ARRAY:
			return "A, B(u32), C(u32, bool)"


def nth[T](items: Iterable[T], index: int) -> T:
	"""
	>>> nth("abc", 2)
	'c'
	"""
	return next(islice(items, index, None))


def roundtrip(msg: Message, decoding: str = ROUNDTRIP) -> str:
	r"""`msg`'s round trip through `decoding`, a generic function of the prelude.

	>>> roundtrip(Message("T0", ()), "roundtrip_strict")
	'fn roundtrip_t0(input: &[u8], out: &mut [u8]) -> usize { roundtrip_strict::<T0>(input, out) }\n'
	"""
	return f"fn {msg.fn_name}(input: &[u8], out: &mut [u8]) -> usize {{ {decoding}::<{msg.name}>(input, out) }}\n"


CBOR_STATIC: Final = backend("cbor-static")
CBOR_STATIC_REPR: Final = backend("cbor-static-repr", repr_attr="\n#[repr(C, u8)]")
CBOR_STATIC_ONESHOT: Final = backend("cbor-static-oneshot", rustflags=("--cfg", "cbor_static_oneshot"))
VARIANTS: Final = (CBOR_STATIC, CBOR_STATIC_REPR, CBOR_STATIC_ONESHOT)
CBOR_STATIC_INTKEYS_SLICE: Final = backend("cbor-static-intkeys-slice", form=KeyForm.INTEGER, decoding=SLICES)
CBOR_STATIC_ARRAY_SLICE: Final = backend("cbor-static-array-slice", form=KeyForm.ARRAY, decoding=SLICES)
SLICE_FORMS: Final = (
	CBOR_STATIC_INTKEYS_SLICE,
	backend("cbor-static-intkeys-deny-slice", form=KeyForm.INTEGER, decoding=SLICES, unknown_fields=DENY),
	CBOR_STATIC_ARRAY_SLICE,
)
ENGINE_SLICE: Final = backend(
	"cbor-static-intkeys-engine-slice", form=KeyForm.INTEGER, decoding=SLICES, unknown_fields=STREAMING
)


def lean(form: Backend) -> Backend:
	"""`form` built with the feature lean-errors.

	>>> lean(ENGINE_SLICE).name
	'cbor-static-intkeys-engine-slice-lean'
	>>> lean(ENGINE_SLICE).dependencies().endswith("features = ['lean-errors'] }")
	True
	"""
	return form._replace(
		name=f"{form.name}-lean",
		dependencies=partial(dependency, "lean-errors"),
	)


LEAN_SLICE_FORMS: Final = tuple(map(lean, SLICE_FORMS))
DIRECT_FORMS: Final = (*SLICE_FORMS, *LEAN_SLICE_FORMS)
FORMS: Final = (
	backend("cbor-static-intkeys", form=KeyForm.INTEGER),
	backend("cbor-static-array", form=KeyForm.ARRAY),
	*SLICE_FORMS,
	ENGINE_SLICE,
	*LEAN_SLICE_FORMS,
	lean(ENGINE_SLICE),
)
ONE_WAY_FORMS: Final = tuple(
	backend(f"cbor-static-array-{direction}", form=KeyForm.ARRAY, decoding=f"{direction}_slice")
	for direction in ("decode", "encode")
)
POSTCARD_JOBS: Final = ("trail", "offset", "field", "count", "indef", "partial")
KNOCK_OUTS: Final = {
	**{
		job: (job,)
		for job in (*POSTCARD_JOBS, "break", "wf", "strmajor", "wide", "memcpy", "utf8", "core_utf8")
	},
	"postcard-jobs": POSTCARD_JOBS,
	"minimal": (*POSTCARD_JOBS, "wf", "strmajor", "wide"),
}


def knocked(form: Backend, name: str) -> Backend:
	"""`form` with the knock-outs `name` lists: a probe of what each job costs, never a library shape."""
	return form._replace(
		name=f"{form.name}-ko-{name}",
		rustflags=tuple(f for job in KNOCK_OUTS[name] for f in ("--cfg", f"ko_{job}")),
	)


PROBES: Final = (
	*ONE_WAY_FORMS,
	*map(lean, ONE_WAY_FORMS),
	*(
		knocked(form, name)
		for form in (CBOR_STATIC_ARRAY_SLICE, lean(CBOR_STATIC_ARRAY_SLICE))
		for name in KNOCK_OUTS
	),
	*(knocked(form, name) for form in ONE_WAY_FORMS for name in ("postcard-jobs", "minimal")),
)
