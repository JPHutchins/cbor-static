from pathlib import Path

import pytest

from harness import encode_only
from harness.encode_only import CONTROL, DECODER, Direction


@pytest.mark.parametrize(
	("linked", "code"),
	[
		("<cbor_static::direct::map::Entries>::field::<false>", 1),
		("<cbor_static::direct::read::Reader>::ended", 1),
		("<cbor_static::engine::input::Input>::take_head", 1),
		("cbor_static::wire::parse", 1),
		("<cbor_static::direct::write::Writer>::head", 0),
	],
)
def test_encode_only_firmware_may_link_the_direct_paths_writer_alone(
	linked: str, code: int, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
	def firmware(direction: Direction) -> Path:
		return Path(direction.name)

	def names(elf: Path) -> frozenset[str]:
		return frozenset(DECODER if elf.name == CONTROL.name else (linked,))

	monkeypatch.setattr(encode_only, "HARNESS", tmp_path)
	monkeypatch.setattr(encode_only, "firmware", firmware)
	monkeypatch.setattr(encode_only, "names", names)
	assert encode_only.main() == code
