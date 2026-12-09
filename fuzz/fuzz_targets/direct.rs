#![no_main]

libfuzzer_sys::fuzz_target!(|input: &[u8]| {
    cbor_static_fuzz::direct!(
        input,
        [
            fuzz_fixtures::positional::Point,
            fuzz_fixtures::positional::Tabled,
            fuzz_fixtures::positional::Command<'_>,
            fuzz_fixtures::positional::Reading<'_>,
            fuzz_fixtures::keyed::Labelled<'_>,
            fuzz_fixtures::keyed::Denied,
            fuzz_fixtures::keyed::Kind,
            fuzz_fixtures::keyed::Message<'_>,
        ]
    );
});
