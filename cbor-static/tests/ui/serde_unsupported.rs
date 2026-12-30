#[derive(cbor_static::Cbor)]
struct Aliased {
    #[serde(alias = "identifier")]
    id: u32,
}

#[derive(cbor_static::Cbor)]
struct With {
    #[serde(with = "module")]
    id: u32,
}

#[derive(cbor_static::Cbor)]
struct WithinSerdeBytes {
    #[serde(with = "serde_bytes::ByteBuf")]
    id: u32,
}

#[derive(cbor_static::Cbor)]
struct Serialize {
    #[serde(serialize_with = "module::serialize")]
    id: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(from = "u32")]
struct From {
    id: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(into = "u32")]
struct Into {
    id: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(try_from = "u32")]
struct TryFrom {
    id: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(bound = "")]
struct Bound {
    id: u32,
}

#[derive(cbor_static::Cbor)]
enum Other {
    Known(u32),
    #[serde(other)]
    Unknown,
}

#[derive(cbor_static::Cbor)]
struct NamedByDirection {
    #[serde(rename(serialize = "identifier"))]
    id: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
struct CasedByDirection {
    id: u32,
}

#[derive(cbor_static::Cbor)]
struct OmittedIfEmpty {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ids: Vec<u32>,
}

#[derive(cbor_static::Cbor)]
struct DefaultOfATrait {
    #[serde(default = "<u32 as Default>::default")]
    id: u32,
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
#[serde(rename_all_fields = "camelCase")]
enum CasedFields {
    Known { id: u32 },
}

fn main() {}
