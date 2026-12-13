"""R-007: per-type nesting depth, type-derived stack and encoder/decoder state RAM, measured on thumbv7m."""

import struct
import sys
from typing import TYPE_CHECKING, Final

from harness import markdown
from harness.backends.backend import ROOT
from harness.backends.cbor_static import CBOR_STATIC, dependency
from harness.elf import symbol_bytes, symbols
from harness.generate import messages, render_message
from harness.markdown import Align, Column
from harness.measure import CRATES, GATE_TARGET, HARNESS, build, elf_path, write_crate
from harness.templates import render

if TYPE_CHECKING:
	from collections.abc import Iterable

COLUMNS: Final = ("MAX_DEPTH", "stack (B)", "Encoder (B)", "Decoder (B)")


def main() -> int:
	generated = messages(32, "rich")
	crate = write_crate(
		CRATES / "ram",
		{
			"Cargo.toml": render("Cargo.toml", name="ram", dependencies=dependency()),
			"src/main.rs": render(
				"ram.rs",
				items="\n".join(render_message(CBOR_STATIC, m) for m in generated),
				count=str(len(generated)),
				rows="\n".join(row(m.name, m.lifetime) for m in generated),
			),
		},
	)
	build(crate, GATE_TARGET, "release", (), HARNESS / "ram")
	elf = elf_path(HARNESS / "ram", GATE_TARGET, "release", "ram")
	sizes = struct.iter_unpack(
		"<4I", symbol_bytes(elf, next(s for s in symbols(ROOT, elf) if s.name == "SIZES"))
	)
	text = table(zip((m.name for m in generated), sizes, strict=True))
	(HARNESS / "ram.md").write_text(text + "\n")
	print(text)
	return 0


def table(rows: Iterable[tuple[str, tuple[int, ...]]]) -> str:
	"""
	>>> print(table((("Rich0", (3, 1024, 52, 60)), ("Rich1", (1, 8, 20, 2000)))))
	| rich type (thumbv7m-none-eabi) | MAX_DEPTH | stack (B) | Encoder (B) | Decoder (B) |
	|---|---:|---:|---:|---:|
	| Rich0 | 3 | 1,024 | 52 | 60 |
	| Rich1 | 1 | 8 | 20 | 2,000 |
	"""
	return markdown.table(
		(Column(f"rich type ({GATE_TARGET})"), *(Column(column, Align.NUMBER) for column in COLUMNS)),
		((name, *(f"{n:,}" for n in row_sizes)) for name, row_sizes in rows),
	)


def row(name: str, lifetime: str) -> str:
	ty = f"{name}{lifetime.replace('a', 'static')}"
	return (
		f"    [<{ty} as cbor_static::Encode>::MAX_DEPTH as u32, "
		f"size_of::<<{ty} as cbor_static::Encode>::Stack>() as u32, "
		f"size_of::<cbor_static::Encoder<'static, {ty}>>() as u32, "
		f"size_of::<cbor_static::Decoder<'static, 'static, {ty}>>() as u32],"
	)


if __name__ == "__main__":
	sys.exit(main())
