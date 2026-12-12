#![deny(unsafe_code)]
//! Leaf field types: each maps to engine handlers reached only through its own descriptor (D-22).

use crate::direct::{Reader, Writer};
use crate::engine::{
    DEC_BYTES, DEC_CHAR, DEC_STR, ENC_BYTES, ENC_CHAR, ENC_STR, Item, Pending,
    WrappedOptionDecoding, WrappedOptionEncoding, absent_option, dec_i128, dec_option, dec_scalar,
    dec_u128, enc_i128, enc_option, enc_scalar, enc_u128, none,
};
use crate::error::ErrorKind;
use crate::half::F16;
use crate::lead::Lead;
use crate::schema::{Choice, DecKind, Decode, EncKind, Encode, Order, Payload};
use crate::stack::{Level, depth_of};
use crate::wire::{FALSE, Major, NULL, TRUE, float};

/// A single-item value with no nesting and no borrowed payload.
pub trait Scalar: Copy + 'static {
    const ENCODE_KIND: &'static EncKind = &EncKind::Leaf {
        encode: enc_scalar::<Self>,
        absent: None,
    };
    const DECODE_KIND: &'static DecKind = &DecKind::Leaf {
        decode: dec_scalar::<Self>,
        default: None,
        drop: None,
        payload: Payload::Refused,
    };

    const LEAD: Lead;

    fn encode<H: Heads>(self, out: &mut H) -> H::Written;

    /// # Errors
    /// A type or range mismatch.
    fn decode(item: &Item<'_>) -> Result<Self, ErrorKind>;
}

/// Where a scalar writes its one head: the engine's pending bytes, or the direct path's.
pub trait Heads {
    /// What writing a head returns.
    type Written;

    fn head(&mut self, major: Major, arg: u64) -> Self::Written;

    /// A head whose argument is 32 bits or less.
    fn narrow(&mut self, major: Major, arg: u32) -> Self::Written {
        self.head(major, arg.into())
    }

    fn float(&mut self, shortest: (u8, u64)) -> Self::Written;
}

/// Unsigned integers, `usize` included: no target's `usize` is wider than the wire's `u64`, and
/// decoding narrows with a check (D-12, D-25).
macro_rules! unsigned {
	($($ty:ty),+) => {$(
		impl Scalar for $ty {
			const LEAD: Lead = Lead::UINT;

			fn encode<H: Heads>(self, out: &mut H) -> H::Written {
				match u32::try_from(self) {
					Ok(narrow) if <$ty>::BITS <= 32 => out.narrow(Major::Uint, narrow),
					_ => out.head(Major::Uint, u64::try_from(self).unwrap_or(u64::MAX)),
				}
			}

			fn decode(item: &Item<'_>) -> Result<Self, ErrorKind> {
				Self::try_from(unsigned(item)?).map_err(|_| ErrorKind::OutOfRange)
			}
		}
	)+};
}

/// Signed integers, `isize` included, as [`unsigned!`].
macro_rules! signed {
	($($ty:ty),+) => {$(
		impl Scalar for $ty {
			const LEAD: Lead = Lead::UINT.union(Lead::NINT);

			fn encode<H: Heads>(self, out: &mut H) -> H::Written {
				match (i32::try_from(self), i64::try_from(self).unwrap_or(i64::MIN)) {
					(Ok(value @ 0..), _) if <$ty>::BITS <= 32 => out.narrow(Major::Uint, value.cast_unsigned()),
					(Ok(value), _) if <$ty>::BITS <= 32 => out.narrow(Major::Nint, (!value).cast_unsigned()),
					(_, value @ 0..) => out.head(Major::Uint, value.cast_unsigned()),
					(_, value) => out.head(Major::Nint, (!value).cast_unsigned()),
				}
			}

			fn decode(item: &Item<'_>) -> Result<Self, ErrorKind> {
				Self::try_from(signed(item)?).map_err(|_| ErrorKind::OutOfRange)
			}
		}
	)+};
}

unsigned!(u8, u16, u32, u64, usize);
signed!(i8, i16, i32, i64, isize);

/// `()`, and through it every unit struct, is `null` (D-08).
impl Scalar for () {
    const LEAD: Lead = Lead::NULL;

    fn encode<H: Heads>(self, out: &mut H) -> H::Written {
        out.narrow(Major::Simple, NULL.into())
    }

    fn decode(item: &Item<'_>) -> Result<Self, ErrorKind> {
        match (item.header.major, item.header.info) {
            (Major::Simple, NULL) => Ok(()),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }
}

impl Scalar for bool {
    const LEAD: Lead = Lead::BOOL;

    fn encode<H: Heads>(self, out: &mut H) -> H::Written {
        out.narrow(Major::Simple, if self { TRUE } else { FALSE }.into())
    }

    fn decode(item: &Item<'_>) -> Result<Self, ErrorKind> {
        match (item.header.major, item.header.info) {
            (Major::Simple, FALSE) => Ok(false),
            (Major::Simple, TRUE) => Ok(true),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }
}

impl Scalar for f64 {
    const LEAD: Lead = Lead::FLOAT;

    fn encode<H: Heads>(self, out: &mut H) -> H::Written {
        out.float(float::shortest(self.to_bits()))
    }

    fn decode(item: &Item<'_>) -> Result<Self, ErrorKind> {
        floating(item).map(f64::from_bits)
    }
}

impl Scalar for f32 {
    const LEAD: Lead = Lead::FLOAT;

    fn encode<H: Heads>(self, out: &mut H) -> H::Written {
        out.float(float::shortest(float::from_single(self.to_bits())))
    }

    fn decode(item: &Item<'_>) -> Result<Self, ErrorKind> {
        float::to_single(floating(item)?)
            .map(f32::from_bits)
            .ok_or(ErrorKind::OutOfRange)
    }
}

fn unsigned(item: &Item<'_>) -> Result<u64, ErrorKind> {
    match item.header.major {
        Major::Uint => Ok(item.header.arg),
        Major::Nint => Err(ErrorKind::OutOfRange),
        _ => Err(ErrorKind::TypeMismatch),
    }
}

fn signed(item: &Item<'_>) -> Result<i128, ErrorKind> {
    match item.header.major {
        Major::Uint => Ok(item.header.arg.into()),
        Major::Nint => Ok(!i128::from(item.header.arg)),
        _ => Err(ErrorKind::TypeMismatch),
    }
}

/// The binary64 bits of a float item.
pub(crate) fn floating(item: &Item<'_>) -> Result<u64, ErrorKind> {
    match item.header.major {
        Major::Simple => {
            float::value(item.header.info, item.header.arg).ok_or(ErrorKind::TypeMismatch)
        }
        _ => Err(ErrorKind::TypeMismatch),
    }
}

/// A scalar's `Option` is itself a leaf: no frame, `None` as null.
macro_rules! scalar {
	($($ty:ty),+) => {$(
		#[allow(unsafe_code)]
		unsafe impl Encode for $ty {
			const ENCODE: &'static EncKind = <$ty as Scalar>::ENCODE_KIND;
			type Stack = ();
			const MAX_DEPTH: usize = 0;
			const OPTION_ENCODE: &'static EncKind = &EncKind::Leaf {
				encode: enc_option::<$ty>,
				absent: Some(absent_option::<$ty>),
			};
			const DIRECT_ENCODE: bool = true;
			#[inline]
			fn direct_write(&self, writer: &mut crate::direct::Writer<'_>) -> Result<(), ErrorKind> {
				writer.scalar(*self)
			}
		}

		#[allow(unsafe_code)]
		unsafe impl<'de> Decode<'de> for $ty {
			const DECODE: &'static DecKind = <$ty as Scalar>::DECODE_KIND;
			type Stack = ();
			const MAX_DEPTH: usize = 0;
			const OPTION_DECODE: &'static DecKind = &DecKind::Leaf {
				decode: dec_option::<$ty>,
				default: Some(none::<$ty>),
				drop: None,
				payload: Payload::Refused,
			};
			type OptionStack = ();
			const LEAD: Lead = <$ty as Scalar>::LEAD;
			const CONTIGUOUS: bool = Self::DECODE.takes_payload();
			const NESTED_DECODERS: usize = 0;
			const DIRECT_DECODE: bool = true;
			#[inline]
			fn direct_read(reader: &mut crate::direct::Reader<'de>) -> Result<Self, ErrorKind> {
				reader.scalar()
			}
		}
	)+};
}

pub(crate) use scalar;

/// Any other leaf's `Option` decodes through one frame.
macro_rules! leaf {
    ($ty:ty, $lead:expr, $encode:expr, $decode:expr) => {
        #[allow(unsafe_code)]
        unsafe impl Encode for $ty {
            const ENCODE: &'static EncKind = $encode;
            type Stack = ();
            const MAX_DEPTH: usize = 0;
        }

        #[allow(unsafe_code)]
        unsafe impl<'de> Decode<'de> for $ty {
            const DECODE: &'static DecKind = $decode;
            type Stack = ();
            const MAX_DEPTH: usize = 0;
            type OptionStack = Level<()>;
            const LEAD: Lead = $lead;
            const CONTIGUOUS: bool = Self::DECODE.takes_payload();
            const NESTED_DECODERS: usize = 0;
        }
    };
}

scalar!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);
scalar!((), bool, f32, f64, F16);
#[cfg(feature = "nightly")]
scalar!(f16);
leaf!(
    u128,
    Lead::UINT.union(Lead::TAG),
    &EncKind::Leaf {
        encode: enc_u128,
        absent: None
    },
    &DecKind::Leaf {
        decode: dec_u128,
        default: None,
        drop: None,
        payload: Payload::Refused,
    }
);
leaf!(
    i128,
    Lead::UINT.union(Lead::NINT).union(Lead::TAG),
    &EncKind::Leaf {
        encode: enc_i128,
        absent: None
    },
    &DecKind::Leaf {
        decode: dec_i128,
        default: None,
        drop: None,
        payload: Payload::Refused,
    }
);

#[allow(unsafe_code)]
unsafe impl Encode for &str {
    const ENCODE: &'static EncKind = &ENC_STR;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    const DIRECT_ENCODE: bool = true;
    #[inline]
    fn direct_write(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.str(self)
    }
}

#[allow(unsafe_code)]
unsafe impl<'de: 'a, 'a> Decode<'de> for &'a str {
    const DECODE: &'static DecKind = &DEC_STR;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    type OptionStack = Level<()>;
    const LEAD: Lead = Lead::TEXT;
    const CONTIGUOUS: bool = Self::DECODE.takes_payload();
    const NESTED_DECODERS: usize = 0;
    const DIRECT_DECODE: bool = true;
    #[inline]
    fn direct_read(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        reader.str()
    }
}

/// A one-character text string, which may arrive in chunks.
#[allow(unsafe_code)]
unsafe impl Encode for char {
    const ENCODE: &'static EncKind = &ENC_CHAR;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
}

#[allow(unsafe_code)]
unsafe impl Decode<'_> for char {
    const DECODE: &'static DecKind = &DEC_CHAR;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    type OptionStack = Level<()>;
    const LEAD: Lead = Lead::TEXT;
    const CONTIGUOUS: bool = Self::DECODE.takes_payload();
    const NESTED_DECODERS: usize = 0;
}

#[allow(unsafe_code)]
unsafe impl Encode for &[u8] {
    const ENCODE: &'static EncKind = &ENC_BYTES;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    const DIRECT_ENCODE: bool = true;
    #[inline]
    fn direct_write(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.bytes(self)
    }
}

#[allow(unsafe_code)]
unsafe impl<'de: 'a, 'a> Decode<'de> for &'a [u8] {
    const DECODE: &'static DecKind = &DEC_BYTES;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    type OptionStack = Level<()>;
    const LEAD: Lead = Lead::BYTES;
    const CONTIGUOUS: bool = Self::DECODE.takes_payload();
    const NESTED_DECODERS: usize = 0;
    const DIRECT_DECODE: bool = true;
    #[inline]
    fn direct_read(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        reader.bytes()
    }
}

#[allow(unsafe_code)]
unsafe impl<T: Encode> Encode for Option<T> {
    const ENCODE: &'static EncKind = T::OPTION_ENCODE;
    type Stack = T::Stack;
    const MAX_DEPTH: usize = T::MAX_DEPTH;
    const WRAPPED_ENCODE: &'static EncKind = WrappedOptionEncoding::<T>::ENCODE;
    const ORDER: Order = T::ORDER;
    const CHOICE: Option<Choice<EncKind>> = Choice::optional(T::CHOICE);
    const DIRECT_ENCODE: bool = T::DIRECT_ENCODE;
    fn direct_write(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.option(self.as_ref())
    }
    fn direct_absent(&self) -> bool {
        self.is_none()
    }
}

#[allow(unsafe_code)]
unsafe impl<'de, T: Decode<'de>> Decode<'de> for Option<T> {
    const DECODE: &'static DecKind = T::OPTION_DECODE;
    type Stack = T::OptionStack;
    const MAX_DEPTH: usize = depth_of::<T::OptionStack>();
    const WRAPPED_DECODE: &'static DecKind = WrappedOptionDecoding::<'de, T>::DECODE;
    type OptionStack = Level<Self::Stack>;
    const LEAD: Lead = Lead::NULL.union(T::LEAD);
    const CONTIGUOUS: bool = T::CONTIGUOUS;
    const NESTED_DECODERS: usize = T::NESTED_DECODERS;
    const CHOICE: Option<Choice<DecKind>> = Choice::optional(T::CHOICE);
    const DIRECT_DECODE: bool = T::DIRECT_DECODE;
    const DIRECT_REQUIRED: bool = false;
    fn direct_read(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        reader.option()
    }
    fn direct_absent() -> Result<Self, ErrorKind> {
        Ok(None)
    }
}

impl Heads for Pending {
    type Written = ();

    #[inline]
    fn head(&mut self, major: Major, arg: u64) {
        Self::head(self, major, arg);
    }

    #[inline]
    fn float(&mut self, shortest: (u8, u64)) {
        Self::float(self, shortest);
    }
}
