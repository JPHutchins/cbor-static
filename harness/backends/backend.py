"""The shape every backend fills in, and helpers shared by them."""

import os
from enum import Enum
from pathlib import Path, PurePath
from typing import TYPE_CHECKING, Final, NamedTuple

lazy import tomlkit

from harness.model import EnumDef, Field, FieldKind, KeyForm, Message
from harness.templates import render

if TYPE_CHECKING:
	from collections.abc import Callable

ROOT: Final = Path(__file__).resolve().parents[2]


class Registry(NamedTuple):
	version: str


class Local(NamedTuple):
	path: PurePath


class Dependency(NamedTuple):
	"""A crate's line in a generated `[dependencies]` table; TOML itself writes each value, quoting and
	escaping included.
	"""

	crate: str
	source: Registry | Local
	features: tuple[str, ...] = ()
	default_features: bool = False

	def __str__(self) -> str:
		r"""
		>>> print(Dependency("c", Local(Path("/x/c"))))
		c = { path = "/x/c", default-features = false }
		>>> print(Dependency("c", Registry("=1.2.3"), ("a",)))
		c = { version = "=1.2.3", default-features = false, features = ["a"] }
		>>> print(Dependency("c", Registry("1"), ("a", "b"), default_features=True))
		c = { version = "1", default-features = true, features = ["a", "b"] }
		>>> from pathlib import PureWindowsPath
		>>> windows = Dependency("c", Local(PureWindowsPath('C:\\x\\"q"')))
		>>> print(windows)
		c = { path = "C:\\x\\\"q\"", default-features = false }
		>>> import tomllib
		>>> tomllib.loads(str(windows))["c"]["path"]
		'C:\\x\\"q"'
		"""
		return f"{self.crate} = {{ {', '.join(f'{key} = {tomlkit.item(value).as_string()}' for key, value in self.fields)} }}"

	@property
	def fields(self) -> tuple[tuple[str, str | bool | list[str]], ...]:
		return (
			self.located,
			("default-features", self.default_features),
			*((("features", list(self.features)),) if self.features else ()),
		)

	@property
	def located(self) -> tuple[str, str]:
		match self.source:
			case Registry(version=version):
				return "version", version
			case Local(path=path):
				return "path", str(path)


def serde_dependency(*features: str) -> Dependency:
	return Dependency("serde", Registry("=1.0.230"), ("derive", *features))


def serde_bytes_dependency(*features: str) -> Dependency:
	return Dependency("serde_bytes", Registry("=0.11.19"), features)


SERDE: Final = serde_dependency()
SERDE_BYTES: Final = serde_bytes_dependency()


class Backend(NamedTuple):
	name: str
	dependencies: Callable[[], str]
	prelude: str
	struct_attrs: str
	field_attrs: Callable[[Field, int], str]
	enum_def: Callable[[EnumDef], str]
	impls: Callable[[Message], str]
	roundtrip: Callable[[Message], str]
	rustflags: tuple[str, ...] = ()
	form: KeyForm = KeyForm.TEXT


def rust_type(field: Field) -> str:
	"""
	>>> rust_type(Field("buf", FieldKind.BYTES)), rust_type(Field("err", FieldKind.OPT_U32))
	("&'a [u8]", 'Option<u32>')

	Raises:
		ValueError: If a nested or enum field lacks its target.
	"""
	match (field.kind, field.target):
		case (FieldKind.NESTED, Message() as nested):
			return f"{nested.name}{nested.lifetime}"
		case (FieldKind.ENUM, EnumDef(name)):
			return name
		case (FieldKind.U32, _):
			return "u32"
		case (FieldKind.U64, _):
			return "u64"
		case (FieldKind.I32, _):
			return "i32"
		case (FieldKind.BOOL, _):
			return "bool"
		case (FieldKind.OPT_U32, _):
			return "Option<u32>"
		case (FieldKind.STR, _):
			return "&'a str"
		case (FieldKind.BYTES, _):
			return "&'a [u8]"
		case (FieldKind.NESTED | FieldKind.ENUM, _):
			raise ValueError(f"{field} lacks its target")


def flake_input(variable: str) -> Path:
	"""
	>>> flake_input("MINICBOR").joinpath("minicbor", "Cargo.toml").is_file()
	True
	>>> flake_input("POSTCARD").joinpath("source", "postcard", "Cargo.toml").is_file()
	True
	"""
	return Path(os.environ[variable])


def no_impls(_msg: Message) -> str:
	return ""


class Errors(Enum):
	"""What a round trip does with its error: drops it, or keeps it, so reporting it shows in flash."""

	DROPPED = "roundtrip.rs"
	KEPT = "roundtrip_kept.rs"


def roundtrip_fn(decode: str, encode: str, errors: Errors = Errors.DROPPED) -> Callable[[Message], str]:
	"""
	>>> print(roundtrip_fn("d::<{T}>(input)", "e(&m, out)")(Message("T0", ())), end="")
	fn roundtrip_t0(input: &[u8], out: &mut [u8]) -> usize {
	    d::<T0>(input)
	        .ok()
	        .and_then(|m| e(&m, out))
	        .unwrap_or(0)
	}
	>>> print(roundtrip_fn("d::<{T}>(input)", "e(&m, out)", Errors.KEPT)(Message("T0", ())), end="")
	fn roundtrip_t0(input: &[u8], out: &mut [u8]) -> usize {
	    match d::<T0>(input).and_then(|m| e(&m, out)) {
	        Ok(written) => written,
	        Err(error) => {
	            black_box(error);
	            0
	        }
	    }
	}
	"""
	return lambda msg: render(
		errors.value, fn_name=msg.fn_name, decode=decode.format(T=msg.name), encode=encode
	)


def serde_map_field_attrs(field: Field, _position: int) -> str:
	match field.kind:
		case FieldKind.BYTES:
			return f'#[serde(rename = "{field.key}", borrow, with = "serde_bytes")] '
		case FieldKind.OPT_U32:
			return f'#[serde(rename = "{field.key}", default, skip_serializing_if = "Option::is_none")] '
		case FieldKind.NESTED if field.borrows:
			return f'#[serde(rename = "{field.key}", borrow)] '
		case (
			FieldKind.U32
			| FieldKind.U64
			| FieldKind.I32
			| FieldKind.BOOL
			| FieldKind.STR
			| FieldKind.NESTED
			| FieldKind.ENUM
		):
			return f'#[serde(rename = "{field.key}")] '
