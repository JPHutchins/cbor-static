"""minicbor-derive's integer-keyed map and positional array forms, the peers of cbor-static's."""

from typing import Final, Literal

from harness.backends.backend import Backend, no_impls
from harness.backends.minicbor import MINICBOR_HAND_TEXTKEYS, minicbor
from harness.model import EnumDef, Field, FieldKind, KeyForm

type DerivedForm = Literal[KeyForm.INTEGER, KeyForm.ARRAY]

DERIVE: Final = "#[derive(minicbor::Encode, minicbor::Decode)]"


def backend(name: str, form: DerivedForm) -> Backend:
	return Backend(
		name=name,
		dependencies=lambda: minicbor(("derive",)),
		prelude="",
		struct_attrs=DERIVE + map_attr(form, "\n"),
		field_attrs=field_attrs,
		enum_def=lambda enum: enum_def(enum, form),
		impls=no_impls,
		roundtrip=MINICBOR_HAND_TEXTKEYS.roundtrip,
		form=form,
	)


def map_attr(form: DerivedForm, separator: str) -> str:
	"""
	>>> map_attr(KeyForm.INTEGER, " "), map_attr(KeyForm.ARRAY, " ")
	(' #[cbor(map)]', '')
	"""
	match form:
		case KeyForm.INTEGER:
			return f"{separator}#[cbor(map)]"
		case KeyForm.ARRAY:
			return ""


def field_attrs(field: Field, position: int) -> str:
	"""
	>>> field_attrs(Field("buf", FieldKind.BYTES), 3)
	'#[b(3)] #[cbor(with = "minicbor::bytes")] '
	>>> field_attrs(Field("off", FieldKind.U32), 0)
	'#[n(0)] '
	"""
	return f"#[{'b' if field.borrows else 'n'}({position})] " + (
		'#[cbor(with = "minicbor::bytes")] ' if field.kind == FieldKind.BYTES else ""
	)


def enum_def(enum: EnumDef, form: DerivedForm) -> str:
	return (
		f"{DERIVE}\npub enum {enum.name} {{ #[n(0)] A, #[n(1)] B(#[n(0)] u32), "
		f"#[n(2)]{map_attr(form, ' ')} C {{ #[n(0)] x: u32, #[n(1)] y: bool }} }}\n"
	)


FORMS: Final = (
	backend("minicbor-derive-intkeys", KeyForm.INTEGER),
	backend("minicbor-derive-array", KeyForm.ARRAY),
)
