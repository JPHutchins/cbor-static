#[derive(cbor_static::Cbor)]
struct Reading {
    #[cbor(key = 1, rename = "sensorId")]
    sensor_id: u8,
}

fn main() {}
