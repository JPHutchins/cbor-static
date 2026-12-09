"""Probe for 4.4c, never merged: flat array-form firmware through each decode/encode route, built
in this worktree so every number is a delta between ELFs of one tree.

Usage: PYTHONPATH=. uv run python spike/direct/probe/fw.py <variant>... [--counts 1 2 4]
"""

import sys
from pathlib import Path
from typing import Final

from harness.backends import BACKENDS
from harness.backends.backend import ROOT, path_dependency
from harness.elf import sizes
from harness.generate import messages, render_message
from harness.measure import GATE_TARGET, PROFILES, build, elf_path
from harness.templates import render

OUT: Final = Path(__file__).parent.parent / "out" / "fw"
BACKEND: Final = BACKENDS["cbor-static-array"]
FEED: Final = """    let chunk = black_box(64usize).max(1);
    let mut slot = core::mem::MaybeUninit::<T>::uninit();
    let mut decoder = cbor_static::Decoder::new(&mut slot);
    let _ = input.chunks(chunk).try_for_each(|piece| match decoder.feed(piece) {
        Ok(cbor_static::Fed::NeedInput) => Ok(()),
        _ => Err(()),
    });
    let Ok(value) = decoder.finish() else { return 0 };
    let value = &*value;
"""
INTO: Final = """    let mut slot = core::mem::MaybeUninit::<T>::uninit();
    let Ok(value) = cbor_static::decode_into(input, &mut slot) else { return 0 };
    let value = &*value;
"""
SLICE: Final = """    let Ok(value) = cbor_static::from_slice::<T>(input) else { return 0 };
    let value = &value;
"""
RESUME: Final = """    let chunk = black_box(64usize).max(1);
    let mut encoder = cbor_static::Encoder::new(value);
    out.chunks_mut(chunk)
        .try_fold(0, |written, piece| match encoder.resume(piece) {
            Ok(cbor_static::Progress::NeedSpace(n)) => Ok(written + n),
            Ok(cbor_static::Progress::Done(n)) => Err(written + n),
            Err(_) => Err(0),
        })
        .unwrap_or_else(|written| written)
"""
TO_SLICE: Final = "    cbor_static::to_slice(value, out).unwrap_or(0)\n"
MOVE: Final = INTO + "    let value = unsafe { core::ptr::read(value) };\n    let value = &value;\n"
DECODERS: Final = {"feed": FEED, "into": INTO, "slice": SLICE, "move": MOVE}
ENCODERS: Final = {"resume": RESUME, "slice": TO_SLICE}
OFF: Final = ("--cfg", "cbor_static_direct_off")
KIND: Final = ("--cfg", "cbor_static_direct_kind")
VARIANTS: Final = {
	"stream": (("feed_resume",), ()),
	"slice": (("slice_slice",), ()),
	"slice_kind": (("slice_slice",), KIND),
	"slice_offset": (("slice_slice",), ("--cfg", "cbor_static_direct_offset")),
	"engine_slice": (("slice_slice",), OFF),
	"mixed": (("feed_resume", "slice_slice"), ()),
	"engine_mixed": (("feed_resume", "slice_slice"), OFF),
	"decode_only_slice": (("slice_none",), ()),
	**{
		f"grid_{d}_{e}": ((f"{d}_{e}",), OFF)
		for d in DECODERS
		for e in ENCODERS
	},
}


def route(name: str) -> str:
	decoder, encoder = name.split("_")
	body = DECODERS[decoder] + (ENCODERS[encoder] if encoder != "none" else "    black_box(value);\n    1\n")
	return (
		f"#[inline(never)]\nfn {name}<'a, T: cbor_static::Decode<'a> + cbor_static::Encode + 'a>"
		f"(input: &'a [u8], out: &mut [u8]) -> usize {{\n{body}}}\n"
	)


def main(variants: list[str], counts: tuple[int, ...]) -> None:
	for variant in variants:
		routes, rustflags = VARIANTS[variant]
		for count in counts:
			generated = messages(count, "flat")
			name = f"probe-{variant.replace('_', '-')}-n{count}"
			crate = OUT / name
			files = {
				"Cargo.toml": render(
					"Cargo.toml", name=name, dependencies=path_dependency("cbor-static", ROOT / "cbor-static")
				),
				"src/main.rs": render(
					"main.rs",
					attributes="",
					prelude="\n".join(route(r) for r in routes),
					items="\n".join(render_message(BACKEND, m) for m in generated),
					calls="\n".join(
						f"    black_box({r}::<{m.name}>(input, out));" for m in generated for r in routes
					),
				),
			}
			for relative, content in files.items():
				(crate / relative).parent.mkdir(parents=True, exist_ok=True)
				(crate / relative).write_text(content)
			for profile in PROFILES:
				target = ROOT / "target" / "probe" / variant
				build(crate, GATE_TARGET, profile, rustflags, target)
				elf = elf_path(target, GATE_TARGET, profile, name)
				print(f"{variant} n={count} {profile} flash={sizes(elf).flash} {elf}")


if __name__ == "__main__":
	args = sys.argv[1:]
	at = args.index("--counts") if "--counts" in args else len(args)
	main(args[:at], tuple(int(c) for c in args[at + 1 :]) or (1,))
