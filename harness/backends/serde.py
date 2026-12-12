"""Informational serde baselines: minicbor-serde (CBOR) and postcard (not CBOR)."""

from typing import Final

from harness.backends.backend import (
	SERDE,
	SERDE_BYTES,
	Backend,
	Errors,
	flake_input,
	no_impls,
	path_dependency,
	roundtrip_fn,
	serde_map_field_attrs,
)
from harness.backends.minicbor import MINICBOR_HAND_TEXTKEYS
from harness.model import EnumDef, Field, FieldKind, KeyForm

DERIVE: Final = "#[derive(serde::Serialize, serde::Deserialize)]"


def enum_def(enum: EnumDef) -> str:
	return f"{DERIVE}\npub enum {enum.name} {{ A, B(u32), C {{ x: u32, y: bool }} }}\n"


def positional_field_attrs(field: Field, _position: int) -> str:
	match field.kind:
		case FieldKind.BYTES:
			return '#[serde(borrow, with = "serde_bytes")] '
		case FieldKind.NESTED if field.borrows:
			return "#[serde(borrow)] "
		case (
			FieldKind.U32
			| FieldKind.U64
			| FieldKind.I32
			| FieldKind.BOOL
			| FieldKind.OPT_U32
			| FieldKind.STR
			| FieldKind.NESTED
			| FieldKind.ENUM
		):
			return ""


MINICBOR_SERDE: Final = Backend(
	name="minicbor-serde",
	dependencies=lambda: "\n".join(
		(
			MINICBOR_HAND_TEXTKEYS.dependencies(),
			path_dependency("minicbor-serde", flake_input("MINICBOR") / "minicbor-serde"),
			SERDE,
			SERDE_BYTES,
		)
	),
	prelude="",
	struct_attrs=DERIVE,
	field_attrs=serde_map_field_attrs,
	enum_def=enum_def,
	impls=no_impls,
	roundtrip=roundtrip_fn(
		"minicbor_serde::from_slice::<{T}>(input)", "minicbor_serde::to_slice(&m, out).ok()"
	),
)

POSTCARD: Final = Backend(
	name="postcard",
	dependencies=lambda: "\n".join(
		(path_dependency("postcard", flake_input("POSTCARD") / "source" / "postcard"), SERDE, SERDE_BYTES)
	),
	prelude="",
	struct_attrs=DERIVE,
	field_attrs=positional_field_attrs,
	enum_def=enum_def,
	impls=no_impls,
	roundtrip=roundtrip_fn(
		"postcard::from_bytes::<{T}>(input)", "postcard::to_slice(&m, out).map(|s| s.len())", Errors.KEPT
	),
	form=KeyForm.ARRAY,
)


def one_way(direction: str, body: str) -> Backend:
	return POSTCARD._replace(
		name=f"postcard-{direction}",
		roundtrip=lambda msg: (
			f"fn {msg.fn_name}(input: &[u8], out: &mut [u8]) -> usize {{ {body.format(T=msg.name)} }}\n"
		),
	)


POSTCARD_ONE_WAY: Final = (
	one_way(
		"decode",
		"let _ = out; match postcard::from_bytes::<{T}>(input) {{ Ok(value) => {{ black_box(value); 1 }} Err(error) => {{ black_box(error); 0 }} }}",
	),
	one_way(
		"encode",
		"let _ = input; match postcard::to_slice(unsafe {{ &*(black_box(0x2000_2000usize) as *const {T}) }}, out) {{ Ok(s) => s.len(), Err(error) => {{ black_box(error); 0 }} }}",
	),
)
