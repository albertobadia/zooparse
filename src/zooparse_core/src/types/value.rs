use crate::types::ZooType;

#[derive(Debug, Clone, PartialEq)]
pub enum ZooValue {
    Null,
    Bool(bool),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
    String(String),
    Binary(Vec<u8>),
    Array(Vec<ZooValue>),
    Object(Vec<(String, ZooValue)>),
    PackedU8(Vec<u8>),
    PackedU16(Vec<u16>),
    PackedU32(Vec<u32>),
    PackedU64(Vec<u64>),
    PackedI8(Vec<i8>),
    PackedI16(Vec<i16>),
    PackedI32(Vec<i32>),
    PackedI64(Vec<i64>),
    PackedF32(Vec<f32>),
    PackedF64(Vec<f64>),
    CompressedString(String, i32, usize),
    CompressedBinary(Vec<u8>, i32, usize),
    BigList(Vec<ZooValue>),
}

macro_rules! define_into_packed {
    ($($name:ident, $variant:ident, $ty:ty),* $(,)?) => {
        $(
            pub fn $name(self) -> Option<Vec<$ty>> {
                if let Self::$variant(v) = self { Some(v) } else { None }
            }
        )*
    }
}

impl ZooValue {
    pub fn tag(&self) -> ZooType {
        match self {
            Self::Null => ZooType::Null,
            Self::Bool(_) => ZooType::Bool,
            Self::U8(_) => ZooType::U8,
            Self::U16(_) => ZooType::U16,
            Self::U32(_) => ZooType::U32,
            Self::U64(_) => ZooType::U64,
            Self::I8(_) => ZooType::I8,
            Self::I16(_) => ZooType::I16,
            Self::I32(_) => ZooType::I32,
            Self::I64(_) => ZooType::I64,
            Self::F32(_) => ZooType::F32,
            Self::F64(_) => ZooType::F64,
            Self::String(_) => ZooType::String,
            Self::Binary(_) => ZooType::Binary,
            Self::Array(_) => ZooType::Array,
            Self::Object(_) => ZooType::Object,
            Self::PackedU8(_) => ZooType::PackedU8,
            Self::PackedU16(_) => ZooType::PackedU16,
            Self::PackedU32(_) => ZooType::PackedU32,
            Self::PackedU64(_) => ZooType::PackedU64,
            Self::PackedI8(_) => ZooType::PackedI8,
            Self::PackedI16(_) => ZooType::PackedI16,
            Self::PackedI32(_) => ZooType::PackedI32,
            Self::PackedI64(_) => ZooType::PackedI64,
            Self::PackedF32(_) => ZooType::PackedF32,
            Self::PackedF64(_) => ZooType::PackedF64,
            Self::CompressedString(_, _, _) => ZooType::CompressedString,
            Self::CompressedBinary(_, _, _) => ZooType::CompressedBinary,
            Self::BigList(_) => ZooType::BigList,
        }
    }

    pub fn is_valid_root(&self) -> bool {
        matches!(self, Self::Array(_) | Self::Object(_) | Self::BigList(_))
    }

    define_into_packed!(
        into_packed_u8,
        PackedU8,
        u8,
        into_packed_u16,
        PackedU16,
        u16,
        into_packed_u32,
        PackedU32,
        u32,
        into_packed_u64,
        PackedU64,
        u64,
        into_packed_i8,
        PackedI8,
        i8,
        into_packed_i16,
        PackedI16,
        i16,
        into_packed_i32,
        PackedI32,
        i32,
        into_packed_i64,
        PackedI64,
        i64,
        into_packed_f32,
        PackedF32,
        f32,
        into_packed_f64,
        PackedF64,
        f64,
    );
}

macro_rules! impl_from {
    ($($ty:ty => $variant:ident),* $(,)?) => {
        $(
            impl From<$ty> for ZooValue {
                fn from(v: $ty) -> Self { Self::$variant(v) }
            }
        )*
    }
}

impl_from!(
    bool => Bool,
    u8 => U8,
    u16 => U16,
    u32 => U32,
    u64 => U64,
    i8 => I8,
    i16 => I16,
    i32 => I32,
    i64 => I64,
    f32 => F32,
    f64 => F64,
    String => String,
    Vec<u8> => Binary,
    Vec<u16> => PackedU16,
    Vec<u32> => PackedU32,
    Vec<u64> => PackedU64,
    Vec<i8> => PackedI8,
    Vec<i16> => PackedI16,
    Vec<i32> => PackedI32,
    Vec<i64> => PackedI64,
    Vec<f32> => PackedF32,
    Vec<f64> => PackedF64,
);

impl From<&str> for ZooValue {
    fn from(v: &str) -> Self {
        Self::String(v.to_string())
    }
}
