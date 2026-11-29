mod nothing {
    pub fn encode(_: &u8, _: &mut cbor_static::TokenWriter<'_>) -> Result<(), cbor_static::Error> {
        Ok(())
    }
}

#[derive(cbor_static::Encode)]
struct Version {
    #[cbor(with = nothing, literal = 1)]
    version: u8,
}

fn main() {}
