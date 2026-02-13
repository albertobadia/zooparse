use crate::core::types::ZooType;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tag() {
        assert_eq!(ZooValue::Null.tag(), ZooType::Null);
        assert_eq!(ZooValue::Bool(true).tag(), ZooType::Bool);
        assert_eq!(ZooValue::U8(42).tag(), ZooType::U8);
        assert_eq!(ZooValue::U64(100).tag(), ZooType::U64);
        assert_eq!(ZooValue::I64(-100).tag(), ZooType::I64);
        assert_eq!(ZooValue::F64(2.5).tag(), ZooType::F64);
        assert_eq!(ZooValue::String("hello".into()).tag(), ZooType::String);
        assert_eq!(ZooValue::Binary(vec![1, 2]).tag(), ZooType::Binary);
        assert_eq!(ZooValue::Array(vec![]).tag(), ZooType::Array);
        assert_eq!(ZooValue::Object(vec![]).tag(), ZooType::Object);
        assert_eq!(ZooValue::PackedU64(vec![1, 2]).tag(), ZooType::PackedU64);
        assert_eq!(
            ZooValue::CompressedString("test".into(), 1, 0).tag(),
            ZooType::CompressedString
        );
        assert_eq!(ZooValue::BigList(vec![]).tag(), ZooType::BigList);
    }

    #[test]
    fn test_is_valid_root() {
        assert!(ZooValue::Array(vec![]).is_valid_root());
        assert!(ZooValue::Object(vec![]).is_valid_root());
        assert!(ZooValue::BigList(vec![]).is_valid_root());
        assert!(!ZooValue::Null.is_valid_root());
        assert!(!ZooValue::Bool(true).is_valid_root());
        assert!(!ZooValue::String("test".into()).is_valid_root());
    }

    #[test]
    fn test_into_packed() {
        let packed = ZooValue::PackedU64(vec![1, 2, 3]);
        assert_eq!(packed.into_packed_u64(), Some(vec![1, 2, 3]));

        let packed = ZooValue::PackedU64(vec![1, 2, 3]);
        assert_eq!(packed.into_packed_u32(), None);

        let packed_f32 = ZooValue::PackedF32(vec![1.0, 2.0]);
        assert_eq!(packed_f32.into_packed_f32(), Some(vec![1.0, 2.0]));

        let packed_f32 = ZooValue::PackedF32(vec![1.0, 2.0]);
        assert_eq!(packed_f32.into_packed_f64(), None);
    }

    #[test]
    fn test_from_primitives() {
        let v: ZooValue = true.into();
        assert_eq!(v, ZooValue::Bool(true));

        let v: ZooValue = 42u8.into();
        assert_eq!(v, ZooValue::U8(42));

        let v: ZooValue = 1000u64.into();
        assert_eq!(v, ZooValue::U64(1000));

        let v: ZooValue = (-100i64).into();
        assert_eq!(v, ZooValue::I64(-100));

        let v: ZooValue = 2.5f64.into();
        assert_eq!(v, ZooValue::F64(2.5));
    }

    #[test]
    fn test_from_string() {
        let v: ZooValue = "hello".into();
        assert_eq!(v, ZooValue::String("hello".into()));

        let v: ZooValue = String::from("world").into();
        assert_eq!(v, ZooValue::String("world".into()));
    }

    #[test]
    fn test_from_packed() {
        let v: ZooValue = vec![1u8, 2, 3].into();
        assert_eq!(v, ZooValue::Binary(vec![1, 2, 3]));

        let v: ZooValue = vec![1u64, 2, 3].into();
        assert_eq!(v, ZooValue::PackedU64(vec![1, 2, 3]));

        let v: ZooValue = vec![1.0f32, 2.0].into();
        assert_eq!(v, ZooValue::PackedF32(vec![1.0, 2.0]));
    }
}
