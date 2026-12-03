//! Every shape the OS and Image groups' payloads take, one test each: how the SMP types express
//! it, or, where the derive cannot yet, the nearest form and the check it needs after decoding.

use cbor_static::ErrorKind;

use crate::common::encode;

/// JPHutchins/smp writes maps in RFC 7049's canonical order, shorter keys first. The fields are
/// declared in `smp_group_1.rst`'s order, `image` first, and `#[cbor(length_first)]` sorts them.
#[test]
fn keys_are_written_shorter_first() {
    use cbor_static_conformance::smp::image::ImageUploadWriteRequest;

    let written = twin!("image/image_upload_write_request/1");
    let request: ImageUploadWriteRequest = cbor_static::from_slice(written).expect("a record");
    assert_eq!(
        (&written[..5], request.image),
        (b"\xa6\x63len".as_slice(), Some(1))
    );
    assert_eq!(encode(&request).as_deref(), Ok(written));
}

/// `{ * tstr => task }`: tasks keyed by name are a `LinearMap`, which a length-first type writes
/// sorted, whatever order its entries were inserted in.
#[test]
fn a_map_keyed_by_name_is_a_linear_map() {
    use cbor_static_conformance::smp::os::TaskStatisticsReadResponse;

    let written = twin!("os/task_statistics_read_response/1");
    let response: TaskStatisticsReadResponse = cbor_static::from_slice(written).expect("a record");
    let reversed = TaskStatisticsReadResponse {
        tasks: response
            .tasks
            .iter()
            .map(|(name, task)| (*name, *task))
            .collect::<std::vec::Vec<_>>()
            .into_iter()
            .rev()
            .collect(),
    };
    assert_ne!(reversed.tasks.keys().next(), response.tasks.keys().next());
    assert_eq!(encode(&reversed).as_deref(), Ok(written));
}

/// A default Zephyr build names each task by its priority, so two tasks at one priority repeat a
/// key (zephyrproject-rtos/zephyr#126661). A map whose keys repeat is not valid CBOR (RFC 8949
/// §5.6), so it decodes as `DuplicateKey`, where smp keeps the last (#64).
#[test]
fn a_repeated_task_name_is_a_duplicate_key() {
    use cbor_static_conformance::smp::os::{TaskStatisticsReadResponse, TaskStatisticsZephyr};

    let (name, task) = (
        encode(&"-1").expect("the name encodes"),
        encode(&TaskStatisticsZephyr {
            prio: -1,
            tid: 1,
            state: 1,
            ..TaskStatisticsZephyr::default()
        })
        .expect("the task encodes"),
    );
    assert_eq!(
        cbor_static::from_slice::<TaskStatisticsReadResponse>(
            &[b"\xa1\x65tasks\xa2".as_slice(), &name, &task, &name, &task].concat()
        )
        .map_err(|e| e.kind),
        Err(ErrorKind::DuplicateKey)
    );
}

/// Zephyr lists every thread and every heap, so a response can hold more tasks or pools than the
/// types' capacities; one more decodes as `OutOfRange`.
#[test]
fn one_more_task_or_pool_than_the_capacity_is_out_of_range() {
    use cbor_static_conformance::smp::os::{
        MEMORY_POOLS, MemoryPoolStatistics, MemoryPoolStatisticsReadResponse, TASKS, Task,
        TaskStatisticsReadResponse, TaskStatisticsZephyr,
    };
    use heapless::LinearMap;

    let names: std::vec::Vec<std::string::String> = (0..=TASKS).map(|n| n.to_string()).collect();
    assert_eq!(
        cbor_static::from_slice::<TaskStatisticsReadResponse>(
            &[
                b"\xa1\x65tasks".as_slice(),
                &encode(
                    &names
                        .iter()
                        .map(|name| (name.as_str(), Task::Zephyr(TaskStatisticsZephyr::default())))
                        .collect::<LinearMap<_, _, { TASKS + 1 }>>()
                )
                .expect("the tasks encode"),
            ]
            .concat()
        )
        .map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
    assert_eq!(
        cbor_static::from_slice::<MemoryPoolStatisticsReadResponse>(
            &[
                b"\xa1\x66mpools".as_slice(),
                &encode(
                    &names[..=MEMORY_POOLS]
                        .iter()
                        .map(|name| {
                            (
                                name.as_str(),
                                MemoryPoolStatistics {
                                    blksiz: None,
                                    nblks: 1,
                                    nfree: 1,
                                    min: 1,
                                },
                            )
                        })
                        .collect::<LinearMap<_, _, { MEMORY_POOLS + 1 }>>()
                )
                .expect("the pools encode"),
            ]
            .concat()
        )
        .map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `? key => value`: an `Option` that is skipped when `None`, so an absent key stays absent.
#[test]
fn an_optional_key_is_omitted_when_none() {
    use cbor_static_conformance::smp::image::ImageUploadWriteResponse;

    assert_eq!(
        encode(&ImageUploadWriteResponse::default()).as_deref(),
        Ok(twin!("image/image_upload_write_response/1"))
    );
}

/// Zephyr writes indefinite-length maps (`bf … ff`), and cbor-static writes definite lengths
/// only, so the firmware's bytes cannot round-trip. The nearest form is comparing them as data
/// (#64).
#[test]
fn an_indefinite_length_map_is_compared_as_data() {
    use cbor_static_conformance::smp::os::EchoWriteResponse;

    use crate::common::reencode;

    let firmware = twin!("zephyr/os_mgmt_echo/expected_response");
    let response: EchoWriteResponse = cbor_static::from_slice(firmware).expect("firmware's map");
    let definite = encode(&response).expect("the response encodes");
    assert_ne!(definite, firmware);
    assert_eq!(
        reencode::<EchoWriteResponse>(&definite).as_deref(),
        Ok(definite.as_slice())
    );
    assert_eq!(
        cbor_static::from_slice::<EchoWriteResponse>(&definite),
        Ok(response)
    );
}

/// A response is the command's map or an error map. Both begin with a map's head, and an
/// `Outcome` tells them apart by the keys the map holds, errors first.
#[test]
fn a_response_or_an_error_is_told_apart_by_its_keys() {
    use cbor_static_conformance::smp::os::EchoWriteResponse;
    use cbor_static_conformance::smp::{ErrorV1, Outcome};

    let error = twin!("zephyr/os_mgmt_echo/expected_response_no_data");
    assert_eq!(
        cbor_static::from_slice::<Outcome<EchoWriteResponse>>(error),
        Ok(Outcome::ErrorV1(ErrorV1 { rc: 3, rsn: None }))
    );
}

#[test]
fn a_response_is_the_commands_own_through_its_outcome() {
    use cbor_static_conformance::smp::Outcome;
    use cbor_static_conformance::smp::os::EchoWriteResponse;

    let success = twin!("zephyr/os_mgmt_echo/expected_response");
    assert!(matches!(
        cbor_static::from_slice::<Outcome<EchoWriteResponse>>(success),
        Ok(Outcome::Response(EchoWriteResponse {
            r: "short MCUMGR test application message..."
        }))
    ));
}

/// Each type is closed, which is what lets the keys tell them apart.
#[test]
fn an_error_refuses_a_responses_keys() {
    use cbor_static_conformance::smp::ErrorV1;

    assert_eq!(
        cbor_static::from_slice::<ErrorV1>(twin!("zephyr/os_mgmt_echo/expected_response"))
            .map_err(|e| e.kind),
        Err(ErrorKind::UnknownField)
    );
}

#[test]
fn a_response_refuses_an_errors_keys() {
    use cbor_static_conformance::smp::os::EchoWriteResponse;

    assert_eq!(
        cbor_static::from_slice::<EchoWriteResponse>(twin!(
            "zephyr/os_mgmt_echo/expected_response_no_data"
        ))
        .map_err(|e| e.kind),
        Err(ErrorKind::UnknownField)
    );
}

/// smp reads a task as `TaskStatistics`, every field present, then as `TaskStatisticsZephyr`, the
/// fields Zephyr's Kconfig selects: `Task` picks the same by the keys a task's map holds.
#[test]
fn a_task_with_every_field_is_full() {
    use cbor_static_conformance::smp::os::{Task, TaskStatistics};

    let full = TaskStatistics::default();
    assert_eq!(
        cbor_static::from_slice::<Task>(&encode(&full).expect("every field encodes")),
        Ok(Task::Full(full))
    );
}

#[test]
fn a_task_with_the_fields_zephyr_selects_is_zephyr() {
    use cbor_static_conformance::smp::os::{Task, TaskStatisticsZephyr};

    let zephyr = TaskStatisticsZephyr {
        prio: -1,
        tid: 0,
        state: 1,
        ..TaskStatisticsZephyr::default()
    };
    assert_eq!(
        cbor_static::from_slice::<Task>(&encode(&zephyr).expect("the subset encodes")),
        Ok(Task::Zephyr(zephyr))
    );
}

/// A Zephyr task with every field would decode as `Task::Full`, so it does not encode.
#[test]
fn a_zephyr_task_with_every_field_is_out_of_range() {
    use cbor_static_conformance::smp::os::{Task, TaskStatisticsZephyr};

    let every = TaskStatisticsZephyr {
        stkuse: Some(1),
        stksiz: Some(2),
        cswcnt: Some(3),
        runtime: Some(4),
        last_checkin: Some(5),
        next_checkin: Some(6),
        ..TaskStatisticsZephyr::default()
    };
    assert_eq!(
        encode(&Task::Zephyr(every)).map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `"query": "mode"` is a one-value literal: `MCUboot` answers no other query.
#[test]
fn a_query_other_than_mode_is_out_of_range() {
    use cbor_static_conformance::smp::os::MCUbootModeReadRequest;

    assert_eq!(
        cbor_static::from_slice::<MCUbootModeReadRequest>(b"\xa1\x65query\x65other")
            .map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `"no-downgrade": true` is a one-value literal: `MCUboot` sends the key only as `true`.
#[test]
fn no_downgrade_as_false_is_out_of_range() {
    use cbor_static_conformance::smp::os::MCUbootModeReadResponse;

    assert_eq!(
        encode(&MCUbootModeReadResponse {
            mode: 0,
            no_downgrade: Some(false),
        })
        .map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `"no-downgrade": true` is refused as `false` on decoding too.
#[test]
fn no_downgrade_as_false_is_refused_on_decoding() {
    use cbor_static_conformance::smp::os::MCUbootModeReadResponse;

    assert_eq!(
        cbor_static::from_slice::<MCUbootModeReadResponse>(b"\xa2\x64mode\x00\x6cno-downgrade\xf4")
            .map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// Reset's `boot_mode` is `0..=255`: Zephyr decodes it as a `u32` and refuses one above 255
/// (`os_mgmt.c:483, 493-495`).
#[test]
fn a_boot_mode_above_255_is_out_of_range() {
    use cbor_static_conformance::smp::os::ResetWriteRequest;

    assert_eq!(
        cbor_static::from_slice::<ResetWriteRequest>(b"\xa1\x69boot_mode\x19\x01\x2c")
            .map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// A slot holds its size or the errno it failed to open with (`img_mgmt.c:558-565`): a flattened
/// enum, one of whose keys is required.
#[test]
fn a_slot_with_neither_size_nor_rc_is_missing_its_state() {
    use cbor_static_conformance::smp::image::ImageSlot;

    assert_eq!(
        cbor_static::from_slice::<ImageSlot>(b"\xa1\x64slot\x01").map_err(|e| e.kind),
        Err(ErrorKind::MissingField)
    );
}
