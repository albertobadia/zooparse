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
        }
    }

    pub fn is_valid_root(&self) -> bool {
        matches!(self, Self::Array(_) | Self::Object(_))
    }

    pub fn into_packed_u8(self) -> Option<Vec<u8>> {
        if let Self::PackedU8(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_packed_u16(self) -> Option<Vec<u16>> {
        if let Self::PackedU16(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_packed_u32(self) -> Option<Vec<u32>> {
        if let Self::PackedU32(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_packed_u64(self) -> Option<Vec<u64>> {
        if let Self::PackedU64(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_packed_i8(self) -> Option<Vec<i8>> {
        if let Self::PackedI8(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_packed_i16(self) -> Option<Vec<i16>> {
        if let Self::PackedI16(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_packed_i32(self) -> Option<Vec<i32>> {
        if let Self::PackedI32(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_packed_i64(self) -> Option<Vec<i64>> {
        if let Self::PackedI64(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_packed_f32(self) -> Option<Vec<f32>> {
        if let Self::PackedF32(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn into_packed_f64(self) -> Option<Vec<f64>> {
        if let Self::PackedF64(v) = self {
            Some(v)
        } else {
            None
        }
    }
}

impl From<bool> for ZooValue {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}

impl From<u8> for ZooValue {
    fn from(v: u8) -> Self {
        Self::U8(v)
    }
}

impl From<u16> for ZooValue {
    fn from(v: u16) -> Self {
        Self::U16(v)
    }
}

impl From<u32> for ZooValue {
    fn from(v: u32) -> Self {
        Self::U32(v)
    }
}

impl From<u64> for ZooValue {
    fn from(v: u64) -> Self {
        Self::U64(v)
    }
}

impl From<i8> for ZooValue {
    fn from(v: i8) -> Self {
        Self::I8(v)
    }
}

impl From<i16> for ZooValue {
    fn from(v: i16) -> Self {
        Self::I16(v)
    }
}

impl From<i32> for ZooValue {
    fn from(v: i32) -> Self {
        Self::I32(v)
    }
}

impl From<i64> for ZooValue {
    fn from(v: i64) -> Self {
        Self::I64(v)
    }
}

impl From<f32> for ZooValue {
    fn from(v: f32) -> Self {
        Self::F32(v)
    }
}

impl From<f64> for ZooValue {
    fn from(v: f64) -> Self {
        Self::F64(v)
    }
}

impl From<String> for ZooValue {
    fn from(v: String) -> Self {
        Self::String(v)
    }
}

impl From<&str> for ZooValue {
    fn from(v: &str) -> Self {
        Self::String(v.to_string())
    }
}

impl From<Vec<u8>> for ZooValue {
    fn from(v: Vec<u8>) -> Self {
        Self::Binary(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_mapping() {
        assert_eq!(ZooValue::Null.tag(), ZooType::Null);
        assert_eq!(ZooValue::Bool(true).tag(), ZooType::Bool);
        assert_eq!(ZooValue::U64(42).tag(), ZooType::U64);
        assert_eq!(ZooValue::String("hello".into()).tag(), ZooType::String);
        assert_eq!(ZooValue::Array(vec![]).tag(), ZooType::Array);
        assert_eq!(ZooValue::Object(vec![]).tag(), ZooType::Object);
        assert_eq!(ZooValue::PackedF64(vec![]).tag(), ZooType::PackedF64);
    }

    #[test]
    fn valid_root_types() {
        assert!(ZooValue::Array(vec![]).is_valid_root());
        assert!(ZooValue::Object(vec![]).is_valid_root());
        assert!(!ZooValue::Null.is_valid_root());
        assert!(!ZooValue::String("test".into()).is_valid_root());
    }

    #[test]
    fn from_conversions() {
        let v: ZooValue = 42u64.into();
        assert_eq!(v, ZooValue::U64(42));

        let v: ZooValue = "hello".into();
        assert_eq!(v, ZooValue::String("hello".to_string()));

        let v: ZooValue = true.into();
        assert_eq!(v, ZooValue::Bool(true));
    }
}
