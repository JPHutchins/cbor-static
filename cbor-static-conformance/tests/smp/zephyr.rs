//! Zephyr's `MCUmgr` firmware answers in indefinite-length maps. Each array decodes, and the value
//! re-encodes through the indefinite-length encoder to the firmware's bytes, unless its type orders
//! its keys otherwise.

use cbor_static::ErrorKind;
use cbor_static_conformance::smp::ErrorV1;
use cbor_static_conformance::smp::os::{EchoWriteRequest, EchoWriteResponse};

use crate::common::encode_indefinite;

/// The value the indefinite-length `firmware` map decodes to, once it has re-encoded to the
/// firmware's bytes.
macro_rules! firmware {
    ($type:ty, $firmware:expr) => {{
        let firmware = $firmware;
        let value = cbor_static::from_slice::<$type>(firmware).expect("the firmware's map decodes");
        assert_eq!(
            encode_indefinite(&value).as_deref(),
            Ok(firmware),
            "re-encoded as the firmware wrote it"
        );
        value
    }};
}

#[test]
fn echo_command() {
    firmware!(EchoWriteRequest, twin!("zephyr/os_mgmt_echo/command"));
}

#[test]
fn echo_response_echoes_the_command() {
    assert_eq!(
        firmware!(
            EchoWriteResponse,
            twin!("zephyr/os_mgmt_echo/expected_response")
        )
        .r,
        firmware!(EchoWriteRequest, twin!("zephyr/os_mgmt_echo/command")).d
    );
}

#[test]
fn echo_command_without_data_is_missing_its_string() {
    let firmware = twin!("zephyr/os_mgmt_echo/command_no_data");
    assert_eq!(firmware, b"\xbf\xff");
    assert_eq!(
        cbor_static::from_slice::<EchoWriteRequest>(firmware).map_err(|e| e.kind),
        Err(ErrorKind::MissingField)
    );
}

#[test]
fn echo_response_without_data_is_an_error() {
    let firmware = twin!("zephyr/os_mgmt_echo/expected_response_no_data");
    assert_eq!(
        cbor_static::from_slice::<EchoWriteResponse>(firmware).map_err(|e| e.kind),
        Err(ErrorKind::UnknownField)
    );
    firmware!(ErrorV1, firmware);
}

#[test]
fn info_command() {
    use cbor_static_conformance::smp::os::OSApplicationInfoReadRequest;

    firmware!(
        OSApplicationInfoReadRequest,
        twin!("zephyr/os_mgmt_info/command")
    );
}

#[test]
fn info_response() {
    use cbor_static_conformance::smp::os::OSApplicationInfoReadResponse;

    firmware!(
        OSApplicationInfoReadResponse,
        twin!("zephyr/os_mgmt_info/expected_response")
    );
}

#[test]
fn a_legacy_frame_is_unsupported_as_too_old() {
    assert_eq!(
        firmware!(ErrorV1, twin!("zephyr/smp_version/response_old")),
        ErrorV1 { rc: 12, rsn: None }
    );
}

#[test]
fn a_legacy_frame_with_the_original_protocol_is_invalid() {
    assert_eq!(
        firmware!(
            ErrorV1,
            twin!("zephyr/smp_version/response_old_original_protocol")
        ),
        ErrorV1 { rc: 3, rsn: None }
    );
}

/// Zephyr writes the group error's `group` first, and `Err` is `length_first`, which writes `rc`
/// first: the frame compares as data, its re-encoding with the keys swapped.
#[test]
fn a_current_frame_answers_with_a_group_error_whose_keys_are_written_length_first() {
    use cbor_static_conformance::smp::{ErrorV2, error};

    let firmware = twin!("zephyr/smp_version/response_current");
    let value = cbor_static::from_slice::<ErrorV2>(firmware).expect("the firmware's map decodes");
    assert_eq!(
        value,
        ErrorV2 {
            err: error::Err { group: 0, rc: 2 }
        }
    );
    assert_eq!(firmware, b"\xbf\x63err\xbf\x65group\x00\x62rc\x02\xff\xff");
    assert_eq!(
        encode_indefinite(&value).as_deref(),
        Ok(b"\xbf\x63err\xbf\x62rc\x02\x65group\x00\xff\xff".as_slice())
    );
}

#[test]
fn a_frame_too_new_is_unsupported_as_too_new() {
    assert_eq!(
        firmware!(ErrorV1, twin!("zephyr/smp_version/response_new")),
        ErrorV1 { rc: 13, rsn: None }
    );
}
