#![no_main]

use cbor_static_conformance::cose::{
    EncStructure, Encrypt, Encrypt0, GenericHeaders, HeaderMap, Headers, KdfContext, Key, KeySet,
    Mac, Mac0, MacStructure, Message, Protected, Recipients, SigStructure, Sign, Sign1, Signature,
};
use cbor_static_conformance::cwt;

libfuzzer_sys::fuzz_target!(|input: &[u8]| {
    cbor_static_fuzz::typed!(
        input,
        [
            Message<'_>,
            Sign<'_>,
            Signature<'_>,
            Sign1<'_>,
            Encrypt<'_>,
            Recipients<'_>,
            Encrypt0<'_>,
            Mac<'_>,
            Mac0<'_>,
            HeaderMap<'_>,
            Protected<'_>,
            Headers<'_>,
            GenericHeaders<'_>,
            Key<'_>,
            KeySet<'_>,
            #[counted]
            SigStructure<'_>,
            EncStructure<'_>,
            MacStructure<'_>,
            KdfContext<'_>,
            cwt::Claims<'_>,
            cwt::Message<'_>,
        ]
    );
});
