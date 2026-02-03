#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ZooType {
    Null = 0x00,
    Bool = 0x01,
    U8 = 0x02,
    U16 = 0x03,
    U32 = 0x04,
    U64 = 0x05,
    I8 = 0x06,
    I16 = 0x07,
    I32 = 0x08,
    I64 = 0x09,
    F32 = 0x0A,
    F64 = 0x0B,
    String = 0x0C,
    Binary = 0x0D,
    Array = 0x0E,
    Object = 0x0F,
    PackedU8 = 0x10,
    PackedU16 = 0x11,
    PackedU32 = 0x12,
    PackedU64 = 0x13,
    PackedI8 = 0x14,
    PackedI16 = 0x15,
    PackedI32 = 0x16,
    PackedI64 = 0x17,
    PackedF32 = 0x18,
    PackedF64 = 0x19,
}

impl ZooType {
    pub fn from_u8(tag: u8) -> Option<Self> {
        match tag {
            0x00 => Some(Self::Null),
            0x01 => Some(Self::Bool),
            0x02 => Some(Self::U8),
            0x03 => Some(Self::U16),
            0x04 => Some(Self::U32),
            0x05 => Some(Self::U64),
            0x06 => Some(Self::I8),
            0x07 => Some(Self::I16),
            0x08 => Some(Self::I32),
            0x09 => Some(Self::I64),
            0x0A => Some(Self::F32),
            0x0B => Some(Self::F64),
            0x0C => Some(Self::String),
            0x0D => Some(Self::Binary),
            0x0E => Some(Self::Array),
            0x0F => Some(Self::Object),
            0x10 => Some(Self::PackedU8),
            0x11 => Some(Self::PackedU16),
            0x12 => Some(Self::PackedU32),
            0x13 => Some(Self::PackedU64),
            0x14 => Some(Self::PackedI8),
            0x15 => Some(Self::PackedI16),
            0x16 => Some(Self::PackedI32),
            0x17 => Some(Self::PackedI64),
            0x18 => Some(Self::PackedF32),
            0x19 => Some(Self::PackedF64),
            _ => None,
        }
    }

    pub fn is_primitive(self) -> bool {
        matches!(
            self,
            Self::Null
                | Self::Bool
                | Self::U8
                | Self::U16
                | Self::U32
                | Self::U64
                | Self::I8
                | Self::I16
                | Self::I32
                | Self::I64
                | Self::F32
                | Self::F64
        )
    }

    pub fn is_packed(self) -> bool {
        matches!(
            self,
            Self::PackedU8
                | Self::PackedU16
                | Self::PackedU32
                | Self::PackedU64
                | Self::PackedI8
                | Self::PackedI16
                | Self::PackedI32
                | Self::PackedI64
                | Self::PackedF32
                | Self::PackedF64
        )
    }

    pub fn packed_element_size(self) -> Option<usize> {
        match self {
            Self::PackedU8 | Self::PackedI8 => Some(1),
            Self::PackedU16 | Self::PackedI16 => Some(2),
            Self::PackedU32 | Self::PackedI32 | Self::PackedF32 => Some(4),
            Self::PackedU64 | Self::PackedI64 | Self::PackedF64 => Some(8),
            _ => None,
        }
    }

    pub fn fixed_size(self) -> Option<usize> {
        match self {
            Self::Null
            | Self::Bool
            | Self::U8
            | Self::I8
            | Self::U16
            | Self::I16
            | Self::U32
            | Self::I32
            | Self::F32 => Some(8),
            Self::U64 | Self::I64 | Self::F64 => Some(16),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_u8_roundtrip() {
        for tag in 0x00..=0x19 {
            let zoo_type = ZooType::from_u8(tag).unwrap();
            assert_eq!(zoo_type as u8, tag);
        }
    }

    #[test]
    fn from_u8_invalid() {
        assert!(ZooType::from_u8(0x1A).is_none());
        assert!(ZooType::from_u8(0xFF).is_none());
    }

    #[test]
    fn primitive_types() {
        assert!(ZooType::Null.is_primitive());
        assert!(ZooType::Bool.is_primitive());
        assert!(ZooType::U64.is_primitive());
        assert!(!ZooType::String.is_primitive());
        assert!(!ZooType::Array.is_primitive());
        assert!(!ZooType::PackedU64.is_primitive());
    }

    #[test]
    fn packed_element_sizes() {
        assert_eq!(ZooType::PackedU8.packed_element_size(), Some(1));
        assert_eq!(ZooType::PackedU16.packed_element_size(), Some(2));
        assert_eq!(ZooType::PackedU32.packed_element_size(), Some(4));
        assert_eq!(ZooType::PackedU64.packed_element_size(), Some(8));
        assert_eq!(ZooType::PackedF32.packed_element_size(), Some(4));
        assert_eq!(ZooType::PackedF64.packed_element_size(), Some(8));
        assert_eq!(ZooType::U64.packed_element_size(), None);
    }
}
