//! A device answers each command with an `Outcome`: an error of either SMP version, picked by the
//! keys its map holds before the command's own response.

use cbor_static_conformance::smp::image::{ImageEraseResponse, ImageUploadWriteResponse};
use cbor_static_conformance::smp::{ErrorV1, Outcome};

#[test]
fn an_empty_erase_response_is_the_response() {
    assert_eq!(
        cbor_static::from_slice::<Outcome<ImageEraseResponse>>(b"\xa0"),
        Ok(Outcome::Response(ImageEraseResponse {}))
    );
}

/// JPHutchins/smp#81: the legacy erase success, `{rc: 0}`, is version 1's OK status.
#[test]
fn a_legacy_erase_success_is_a_v1_status_of_0() {
    assert_eq!(
        cbor_static::from_slice::<Outcome<ImageEraseResponse>>(b"\xa1\x62rc\x00"),
        Ok(Outcome::ErrorV1(ErrorV1 { rc: 0, rsn: None }))
    );
}

#[test]
fn an_erase_error_is_a_v1_status() {
    assert_eq!(
        cbor_static::from_slice::<Outcome<ImageEraseResponse>>(b"\xa1\x62rc\x03"),
        Ok(Outcome::ErrorV1(ErrorV1 { rc: 3, rsn: None }))
    );
}

/// JPHutchins/smp#81: the legacy upload success holds `rc: 0` beside `off`.
#[test]
fn a_legacy_upload_success_is_the_response() {
    assert_eq!(
        cbor_static::from_slice::<Outcome<ImageUploadWriteResponse>>(b"\xa2\x62rc\x00\x63off\x00"),
        Ok(Outcome::Response(ImageUploadWriteResponse {
            off: Some(0),
            r#match: None,
            rc: Some(0),
        }))
    );
}

#[test]
fn an_upload_error_is_a_v1_status() {
    assert_eq!(
        cbor_static::from_slice::<Outcome<ImageUploadWriteResponse>>(b"\xa1\x62rc\x03"),
        Ok(Outcome::ErrorV1(ErrorV1 { rc: 3, rsn: None }))
    );
}

#[test]
fn a_group_error_is_a_v2_error() {
    use cbor_static_conformance::smp::{ErrorV2, error};

    assert_eq!(
        cbor_static::from_slice::<Outcome<ImageUploadWriteResponse>>(
            b"\xa1\x63err\xa2\x62rc\x03\x65group\x01"
        ),
        Ok(Outcome::ErrorV2(ErrorV2 {
            err: error::Err { group: 1, rc: 3 },
        }))
    );
}

#[test]
fn an_upload_response_of_only_rc_is_refused_before_it_is_written() {
    use cbor_static::ErrorKind;

    let mut out = [0xaa; 16];
    assert_eq!(
        cbor_static::to_slice(
            &Outcome::<ImageUploadWriteResponse>::Response(ImageUploadWriteResponse {
                off: None,
                r#match: None,
                rc: Some(0),
            }),
            &mut out
        )
        .map_err(|e| (e.kind, e.field)),
        Err((ErrorKind::OutOfRange, 0))
    );
    assert_eq!(out, [0xaa; 16]);
}

macro_rules! every_command {
    ($($command:ident: $response:ty),* $(,)?) => {
        $(
            #[test]
            fn $command() {
                assert_eq!(
                    cbor_static::from_slice::<Outcome<$response>>(b"\xa1\x62rc\x03"),
                    Ok(Outcome::ErrorV1(ErrorV1 { rc: 3, rsn: None }))
                );
            }
        )*
    };
}

/// Each command's `Outcome`, whose variants a decoder must each reach, takes `{rc: 3}` as version
/// 1's status.
mod a_v1_status_through_the_outcome_of {
    use cbor_static_conformance::smp::{ErrorV1, Outcome, image, os};

    every_command! {
        echo_write: os::EchoWriteResponse,
        task_statistics_read: os::TaskStatisticsReadResponse,
        memory_pool_statistics_read: os::MemoryPoolStatisticsReadResponse,
        date_time_read: os::DateTimeReadResponse,
        date_time_write: os::DateTimeWriteResponse,
        reset_write: os::ResetWriteResponse,
        mcumgr_parameters_read: os::MCUMgrParametersReadResponse,
        os_application_info_read: os::OSApplicationInfoReadResponse,
        bootloader_information_read: os::BootloaderInformationReadResponse,
        mcuboot_mode_read: os::MCUbootModeReadResponse,
        image_states_read: image::ImageStatesReadResponse,
        image_states_write: image::ImageStatesWriteResponse,
        image_upload_write: image::ImageUploadWriteResponse,
        image_erase: image::ImageEraseResponse,
        image_slot_info_read: image::ImageSlotInfoReadResponse,
    }
}
