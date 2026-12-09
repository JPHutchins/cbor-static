"""Spike for #99, never merged: renders the direct path's derive-shaped code for harness.generate's
flat messages, the firmware that measures it, and the host tests that hold it to the engine.

Usage: PYTHONPATH=. uv run python spike/direct/gen.py
"""

from pathlib import Path
from typing import Final

from harness.backends import BACKENDS
from harness.backends.backend import ROOT, path_dependency
from harness.generate import messages, render_message
from harness.model import Field, FieldKind, KeyForm, Message
from harness.templates import render
from harness.values import value

OUT: Final = Path(__file__).parent / "out"
FORMS: Final = {
	"array": (KeyForm.ARRAY, False, False),
	"intkeys": (KeyForm.INTEGER, False, False),
	"intkeys_deny": (KeyForm.INTEGER, True, False),
	"intkeys_table": (KeyForm.INTEGER, False, True),
	"intkeys_table_deny": (KeyForm.INTEGER, True, True),
}
DENY: Final = "\n#[serde(deny_unknown_fields)]"
COUNTS: Final = (1, 2, 4, 8, 16, 32)
VARIANTS: Final = 3
READ: Final = {
	FieldKind.U32: "u32",
	FieldKind.U64: "u64",
	FieldKind.I32: "i32",
	FieldKind.BOOL: "bool",
	FieldKind.OPT_U32: "option_u32",
	FieldKind.STR: "str",
	FieldKind.BYTES: "bytes",
}
TYPES: Final = {
	FieldKind.U32: "u32",
	FieldKind.U64: "u64",
	FieldKind.I32: "i32",
	FieldKind.BOOL: "bool",
	FieldKind.OPT_U32: "Option<u32>",
	FieldKind.STR: "&'de str",
	FieldKind.BYTES: "&'de [u8]",
}
PRELUDE: Final = """use cbor_static::ErrorKind;
use cbor_static::__private::direct::{self, Direct, Key, Reader, Writer};

fn roundtrip<'a, T: Direct<'a>>(input: &'a [u8], out: &mut [u8]) -> usize {
    direct::from_slice::<T>(input).and_then(|value| direct::to_slice(&value, out)).unwrap_or(0)
}
"""


def main() -> None:
	for suffix, (form, deny, table) in FORMS.items():
		for count in COUNTS:
			write(OUT / f"fw-{suffix}-n{count}", firmware(form, deny, table, suffix, count))
		write(OUT / "equiv", {f"tests/{suffix}.rs": equivalence(form, deny, table, suffix)})
	write(
		OUT / "equiv",
		{
			"Cargo.toml": render(
				"Cargo.toml",
				name="direct-equiv",
				dependencies=path_dependency("cbor-static", ROOT / "cbor-static"),
			),
			"src/lib.rs": "",
			"tests/common.rs": (Path(__file__).parent / "common.rs").read_text(),
		},
	)


def write(root: Path, files: dict[str, str]) -> None:
	for relative, content in files.items():
		(root / relative).parent.mkdir(parents=True, exist_ok=True)
		(root / relative).write_text(content)


def firmware(form: KeyForm, deny: bool, table: bool, suffix: str, count: int) -> dict[str, str]:
	generated = messages(count, "flat")
	return {
		"Cargo.toml": render(
			"Cargo.toml",
			name=f"direct-{suffix}-n{count}",
			dependencies=path_dependency("cbor-static", ROOT / "cbor-static"),
		),
		"src/main.rs": render(
			"main.rs",
			attributes="",
			prelude=PRELUDE,
			items="\n".join(
				direct_type(m, form, deny, table)
				+ f"fn {m.fn_name}(input: &[u8], out: &mut [u8]) -> usize {{ roundtrip::<{m.name}>(input, out) }}\n"
				for m in generated
			),
			calls="\n".join(f"    black_box({m.fn_name}(input, out));" for m in generated),
		),
	}


def direct_type(msg: Message, form: KeyForm, deny: bool, table: bool, derives: str = "") -> str:
	lifetime = "<'de>" if msg.borrows else ""
	fields = "".join(f"    pub {f.ident}: {TYPES[f.kind]},\n" for f in msg.fields)
	return (
		f"{derives}pub struct {msg.name}{lifetime} {{\n{fields}}}\n\n"
		f"impl<'de> Direct<'de> for {msg.name}{lifetime} {{\n"
		f"    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {{\n{(table_decode(msg, deny) if table else decode(msg, form, deny))}    }}\n\n"
		f"    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {{\n{encode(msg, form)}"
		"        Ok(())\n    }\n}\n"
	)


def decode(msg: Message, form: KeyForm, deny: bool) -> str:
	match form:
		case KeyForm.ARRAY:
			return (
				"        let mut items = reader.array()?;\n        let value = Self {\n"
				+ "".join(
					f"            {f.ident}: items.{'optional' if f.kind == FieldKind.OPT_U32 else 'required'}"
					f"(reader, Reader::{READ[f.kind]})?,\n"
					for f in msg.fields
				)
				+ "        };\n        items.finish(reader)?;\n        Ok(value)\n"
			)
		case KeyForm.INTEGER:
			return (
				"".join(f"        let mut {f.ident} = None;\n" for f in msg.fields)
				+ "        let mut entries = reader.map()?;\n        while entries.next(reader)? {\n"
				"            match reader.key()? {\n"
				+ "".join(
					f"                Key::Uint({position}) => Reader::once(&mut {f.ident}, reader.{READ[f.kind]}()?)?,\n"
					for position, f in enumerate(msg.fields)
				)
				+ ("                _ => return Err(ErrorKind::UnknownField),\n" if deny else "                key => reader.skip_entry(key)?,\n")
				+ "            }\n        }\n        Ok(Self {\n"
				+ "".join(f"            {f.ident}: {finish(f)},\n" for f in msg.fields)
				+ "        })\n"
			)
		case KeyForm.TEXT:
			raise ValueError("the spike covers the array and integer-keyed forms")


def table_decode(msg: Message, deny: bool) -> str:
	"""Integer keys looked up in a table per type, with one shared lookup, as the engine does."""
	return (
		f"        const KEYS: &[i64] = &[{', '.join(map(str, range(len(msg.fields))))}];\n"
		+ "".join(f"        let mut {f.ident} = None;\n" for f in msg.fields)
		+ "        let mut entries = reader.map()?;\n        let mut seen = 0;\n"
		f"        while let Some(field) = reader.field(&mut entries, KEYS, &mut seen, Reader::{'refuse' if deny else 'skip_entry'})? {{\n"
		"            match field {\n"
		+ "".join(f"                {position} => {f.ident} = Some(reader.{READ[f.kind]}()?),\n" for position, f in enumerate(msg.fields))
		+ "                _ => {}\n            }\n        }\n        Ok(Self {\n"
		+ "".join(f"            {f.ident}: {finish(f)},\n" for f in msg.fields)
		+ "        })\n"
	)


def finish(field: Field) -> str:
	return f"{field.ident}.flatten()" if field.kind == FieldKind.OPT_U32 else f"{field.ident}.ok_or(ErrorKind::MissingField)?"


def encode(msg: Message, form: KeyForm) -> str:
	match form:
		case KeyForm.ARRAY:
			return array_encode(msg)
		case KeyForm.INTEGER:
			required = sum(f.kind != FieldKind.OPT_U32 for f in msg.fields)
			present = "".join(
				f" + u64::from(self.{f.ident}.is_some())" for f in msg.fields if f.kind == FieldKind.OPT_U32
			)
			return f"        writer.map({required}{present})?;\n" + "".join(
				f"        if let Some(value) = self.{f.ident} {{\n            writer.key({position})?;\n"
				f"            writer.u32(value)?;\n        }}\n"
				if f.kind == FieldKind.OPT_U32
				else f"        writer.key({position})?;\n        writer.{READ[f.kind]}(self.{f.ident})?;\n"
				for position, f in enumerate(msg.fields)
			)
		case KeyForm.TEXT:
			raise ValueError("the spike covers the array and integer-keyed forms")


def array_encode(msg: Message) -> str:
	"""Trailing `None`s are left off, as the engine leaves them, so the length counts up to the last
	field written.
	"""
	fixed = len(msg.fields) - trailing_options(msg)
	written = "".join(f"        writer.{READ[f.kind]}(self.{f.ident})?;\n" for f in msg.fields[:fixed])
	if fixed == len(msg.fields):
		return f"        writer.array({fixed})?;\n" + written
	optional = msg.fields[fixed:]
	present = (
		"        let len = "
		+ " else ".join(
			f"if self.{f.ident}.is_some() {{ {fixed + index + 1} }}"
			for index, f in reversed(list(enumerate(optional)))
		)
		+ f" else {{ {fixed} }};\n"
	)
	return (
		present
		+ "        writer.array(len)?;\n"
		+ written
		+ "".join(
			f"        if len > {fixed + index} {{\n            writer.option_u32(self.{f.ident})?;\n        }}\n"
			for index, f in enumerate(optional)
		)
	)


def trailing_options(msg: Message) -> int:
	return next(
		(index for index, f in enumerate(reversed(msg.fields)) if f.kind != FieldKind.OPT_U32), len(msg.fields)
	)


def equivalence(form: KeyForm, deny: bool, table: bool, suffix: str) -> str:
	generated = messages(COUNTS[-1], "flat")
	backend = BACKENDS[f"cbor-static-{suffix.split('_')[0]}"]
	engine = "\n".join(
		render_message(backend, m).replace(backend.struct_attrs, backend.struct_attrs + (DENY if deny else "") + "\n#[derive(Debug)]")
		for m in generated
	)
	direct = "\n".join(direct_type(m, form, deny, table, "#[derive(Debug)]\n") for m in generated)
	tests = "\n".join(
		f"#[test]\nfn {m.name.lower()}() {{\n"
		f"    let values = [{', '.join(value(m, variant, 'engine') for variant in range(VARIANTS))}];\n"
		f"    common::check(&values.map(|v| common::encoded(&v)), common::Form::{form.name.capitalize()}, |bytes: &[u8]| common::same::<engine::{m.name}, direct_types::{m.name}>(bytes));\n"
		"}\n"
		for m in generated
	)
	return (
		"#![allow(dead_code, clippy::all)]\nmod common;\n\n"
		f"mod engine {{\n{engine}\n}}\n\nmod direct_types {{\n"
		"use cbor_static::ErrorKind;\nuse cbor_static::__private::direct::{Direct, Key, Reader, Writer};\n\n"
		f"{direct}\n}}\n\n{tests}"
	)


if __name__ == "__main__":
	main()
