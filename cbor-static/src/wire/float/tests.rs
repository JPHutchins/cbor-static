use super::{BINARY16, DOUBLE, HALF, SINGLE, deterministic, from_single, shortest, to_single};

#[test]
fn rfc8949_appendix_a_floats_take_their_shortest_width() {
    use super::value;

    let cases: [(f64, u8, u64); 14] = [
        (0.0, HALF, 0x0000),
        (-0.0, HALF, 0x8000),
        (1.0, HALF, 0x3c00),
        (1.5, HALF, 0x3e00),
        (65504.0, HALF, 0x7bff),
        (5.960_464_477_539_063e-8, HALF, 0x0001),
        (6.103_515_625e-5, HALF, 0x0400),
        (-4.0, HALF, 0xc400),
        (f64::INFINITY, HALF, 0x7c00),
        (f64::NEG_INFINITY, HALF, 0xfc00),
        (100_000.0, SINGLE, 0x47c3_5000),
        (3.402_823_466_385_288_6e38, SINGLE, 0x7f7f_ffff),
        (1.1, DOUBLE, 0x3ff1_9999_9999_999a),
        (-4.1, DOUBLE, 0xc010_6666_6666_6666),
    ];
    for (number, info, bits) in cases {
        assert_eq!(shortest(number.to_bits()), (info, bits), "{number}");
        assert_eq!(value(info, bits), Some(number.to_bits()), "{number}");
    }
}

#[test]
fn nan_payloads_survive_narrowing_only_when_exact() {
    assert_eq!(shortest(0x7ff8_0000_0000_0000), (HALF, 0x7e00));
    assert_eq!(shortest(0x7ff8_0000_2000_0000), (SINGLE, 0x7fc0_0001));
    assert_eq!(
        shortest(0x7ff8_0000_0000_0001),
        (DOUBLE, 0x7ff8_0000_0000_0001)
    );
}

#[test]
fn single_nan_payloads_widen_exactly() {
    let cases: [(u32, u64, (u8, u64)); 4] = [
        (0x7f80_0001, 0x7ff0_0000_2000_0000, (SINGLE, 0x7f80_0001)),
        (0xff80_0001, 0xfff0_0000_2000_0000, (SINGLE, 0xff80_0001)),
        (0x7fff_ffff, 0x7fff_ffff_e000_0000, (SINGLE, 0x7fff_ffff)),
        (0x7fc0_0000, 0x7ff8_0000_0000_0000, (HALF, 0x7e00)),
    ];
    for (single, double, narrowest) in cases {
        assert_eq!(from_single(single), double, "{single:x}");
        assert_eq!(shortest(double), narrowest, "{single:x}");
        assert_eq!(to_single(double), Some(single), "{single:x}");
    }
}

#[test]
fn every_binary16_narrows_back_and_is_shortest() {
    for half in (0..=u16::MAX).step_by(if cfg!(miri) { 257 } else { 1 }) {
        let widened = BINARY16.widen(half.into());
        assert_eq!(BINARY16.narrow(widened), Some(half.into()), "{half:04x}");
        assert_eq!(shortest(widened), (HALF, half.into()), "{half:04x}");
    }
}

#[test]
fn every_binary16_is_exactly_a_binary32_and_narrows_back() {
    use super::{half_to_single, to_half};

    for half in (0..=u16::MAX).step_by(if cfg!(miri) { 257 } else { 1 }) {
        let widened = BINARY16.widen(half.into());
        assert_eq!(
            to_single(widened).map(from_single),
            Some(widened),
            "{half:04x}"
        );
        assert_eq!(
            half_to_single(half),
            to_single(widened).unwrap_or(0),
            "{half:04x}"
        );
        assert_eq!(to_half(widened), Some(half), "{half:04x}");
    }
    assert_eq!(to_half(from_single(0x3dcc_cccd)), None);
}

#[test]
fn every_binary16_is_deterministic_but_the_other_nans() {
    use super::{BINARY32, CANONICAL_NAN};

    for half in (0..=u16::MAX).step_by(if cfg!(miri) { 257 } else { 1 }) {
        let nan = half & 0x7c00 == 0x7c00 && half & 0x3ff != 0;
        assert_eq!(
            deterministic(HALF, half.into()),
            !nan || u64::from(half) == CANONICAL_NAN,
            "{half:04x}"
        );
        let widened = BINARY16.widen(half.into());
        assert!(!deterministic(DOUBLE, widened), "{half:04x}");
        assert!(
            BINARY32
                .narrow(widened)
                .is_none_or(|single| !deterministic(SINGLE, single)),
            "{half:04x}"
        );
    }
}

#[test]
fn a_wider_float_is_deterministic_only_when_no_narrower_width_is_exact() {
    let cases: [(u8, u64, bool); 8] = [
        (SINGLE, 0x47c3_5000, true),
        (SINGLE, 0x3f80_0000, false),
        (SINGLE, 0x7fc0_0001, false),
        (DOUBLE, 0x3ff1_9999_9999_999a, true),
        (DOUBLE, 0x40f8_6a00_0000_0000, false),
        (DOUBLE, 0x7ff8_0000_0000_0001, false),
        (HALF, 0xfe00, false),
        (HALF, 0x7c00, true),
    ];
    for (info, arg, expected) in cases {
        assert_eq!(deterministic(info, arg), expected, "{info} {arg:x}");
    }
    assert!(!deterministic(24, 0));
}

#[test]
fn single_boundaries_widen_to_their_ieee_value_and_narrow_back() {
    for single in [
        0x0000_0001_u32,
        0x0000_0003,
        0x007f_ffff,
        0x0080_0000,
        0x0080_0001,
        0x3380_0000,
        0x3380_0001,
        0x387f_c000,
        0x3880_0000,
        0x3f80_0000,
        0x477f_e000,
        0x477f_f000,
        0x4780_0000,
        0x7f7f_ffff,
        0x7f80_0000,
        0x8000_0000,
        0x8000_0001,
        0xff7f_ffff,
    ] {
        assert_eq!(
            from_single(single),
            f64::from(f32::from_bits(single)).to_bits(),
            "{single:08x}"
        );
        assert_eq!(to_single(from_single(single)), Some(single), "{single:08x}");
    }
}

#[test]
fn doubles_between_the_formats_stay_double() {
    for double in [
        0x0000_0000_0000_0001_u64,
        0x000f_ffff_ffff_ffff,
        0x3690_0000_0000_0000,
        0x3e70_0000_0000_0001,
        0x47f0_0000_0000_0000,
        0x7fef_ffff_ffff_ffff,
        0x7ff0_0000_0000_0001,
    ] {
        assert_eq!(shortest(double), (DOUBLE, double), "{double:016x}");
        assert_eq!(to_single(double), None, "{double:016x}");
    }
    assert_eq!(shortest(0x36a0_0000_0000_0000), (SINGLE, 0x0000_0001));
}
