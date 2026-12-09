#![no_main]

libfuzzer_sys::fuzz_target!(|input: &[u8]| {
    fuzz_fixtures::each_rich!(cbor_static_fuzz::typed, input);
    cbor_static_fuzz::typed!(
        input,
        [
            fuzz_fixtures::positional::Index<'_>,
            #[counted]
            fuzz_fixtures::positional::Counted,
            fuzz_fixtures::positional::Tabled,
            fuzz_fixtures::positional::External,
            fuzz_fixtures::positional::Untagged,
        ]
    );
});
