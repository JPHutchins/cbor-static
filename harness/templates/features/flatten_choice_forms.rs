#[derive(cbor_static::Cbor)]
pub enum S${i} {
    #[serde(rename = "s")]
    A${i}(u32),
    #[serde(rename = "r")]
    B${i}(u32),
}

#[derive(cbor_static::Cbor)]
#[repr(u8)]
#[cbor(index)]
pub enum K${i} {
    F${i}(u32) = 5,
    P${i}(u32) = 6,
}

#[derive(cbor_static::Cbor)]
pub struct Ts${i} {
    pub a${i}: u32,
    #[cbor(flatten)]
    pub c${i}: S${i},
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
pub struct Td${i} {
    pub a${i}: u32,
    #[cbor(flatten)]
    pub c${i}: S${i},
}

#[derive(cbor_static::Cbor)]
pub struct To${i} {
    pub a${i}: u32,
    #[cbor(flatten)]
    pub c${i}: S${i},
    #[cbor(other)]
    pub o${i}: cbor_static::Skipped,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
pub struct Id${i} {
    #[cbor(key = 1)]
    pub a${i}: u32,
    #[cbor(flatten)]
    pub c${i}: K${i},
}

#[derive(cbor_static::Cbor)]
pub struct Io${i} {
    #[cbor(key = 1)]
    pub a${i}: u32,
    #[cbor(flatten)]
    pub c${i}: K${i},
    #[cbor(other)]
    pub o${i}: cbor_static::Skipped,
}

#[derive(cbor_static::Cbor)]
pub struct Ms${i} {
    pub a${i}: u32,
    #[cbor(flatten)]
    pub c${i}: K${i},
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
pub struct Md${i} {
    pub a${i}: u32,
    #[cbor(flatten)]
    pub c${i}: K${i},
}

#[derive(cbor_static::Cbor)]
pub struct Mo${i} {
    pub a${i}: u32,
    #[cbor(flatten)]
    pub c${i}: K${i},
    #[cbor(other)]
    pub o${i}: cbor_static::Skipped,
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct T${i} {
    pub ts${i}: Ts${i},
    pub td${i}: Td${i},
    pub to${i}: To${i},
    pub id${i}: Id${i},
    pub io${i}: Io${i},
    pub ms${i}: Ms${i},
    pub md${i}: Md${i},
    pub mo${i}: Mo${i},
}
