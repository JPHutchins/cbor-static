"""Codec backends: how each crate spells message structs, enums and a decode-then-encode round trip."""

from typing import TYPE_CHECKING, Final

from harness.backends.backend import rust_type as rust_type
from harness.backends.cbor_static import FORMS as CBOR_STATIC_FORMS
from harness.backends.cbor_static import PROBES, VARIANTS
from harness.backends.cbor_static_serde import CBOR_STATIC_SERDE
from harness.backends.minicbor import MINICBOR_HAND_TEXTKEYS
from harness.backends.minicbor_derive import FORMS as MINICBOR_DERIVE_FORMS
from harness.backends.serde import MINICBOR_SERDE, POSTCARD, POSTCARD_ONE_WAY

if TYPE_CHECKING:
	from collections.abc import Mapping

	from harness.backends.backend import Backend

BACKENDS: Final[Mapping[str, Backend]] = {
	backend.name: backend
	for backend in (
		*VARIANTS,
		*CBOR_STATIC_FORMS,
		CBOR_STATIC_SERDE,
		MINICBOR_HAND_TEXTKEYS,
		*MINICBOR_DERIVE_FORMS,
		MINICBOR_SERDE,
		POSTCARD,
		*PROBES,
		*POSTCARD_ONE_WAY,
	)
}
