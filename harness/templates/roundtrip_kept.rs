fn $fn_name(input: &[u8], out: &mut [u8]) -> usize {
    match $decode.and_then(|m| $encode) {
        Ok(written) => written,
        Err(error) => {
            black_box(error);
            0
        }
    }
}
