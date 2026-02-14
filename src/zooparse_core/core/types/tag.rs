macro_rules! define_zoo_types {
    ($($variant:ident = $tag:expr, $prim:expr, $pack:expr, $elem:expr, $fixed:expr;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[repr(u8)]
        pub enum ZooType {
            $($variant = $tag,)*
        }

        impl ZooType {
            pub fn from_u8(tag: u8) -> Option<Self> {
                match tag {
                    $($tag => Some(Self::$variant),)*
                    _ => None,
                }
            }

            pub fn is_primitive(self) -> bool {
                match self {
                    $(Self::$variant => $prim,)*
                }
            }

            pub fn is_packed(self) -> bool {
                match self {
                    $(Self::$variant => $pack,)*
                }
            }

            pub fn packed_element_size(self) -> Option<usize> {
                match self {
                    $(Self::$variant => $elem,)*
                }
            }

            pub fn fixed_size(self) -> Option<usize> {
                match self {
                    $(Self::$variant => $fixed,)*
                }
            }
        }
    }
}

define_zoo_types!(
    Null       = 0x00, true,  false, None,    Some(8);
    Bool       = 0x01, true,  false, None,    Some(8);
    U8         = 0x02, true,  false, None,    Some(8);
    U16        = 0x03, true,  false, None,    Some(8);
    U32        = 0x04, true,  false, None,    Some(8);
    U64        = 0x05, true,  false, None,    Some(16);
    I8         = 0x06, true,  false, None,    Some(8);
    I16        = 0x07, true,  false, None,    Some(8);
    I32        = 0x08, true,  false, None,    Some(8);
    I64        = 0x09, true,  false, None,    Some(16);
    F32        = 0x0A, true,  false, None,    Some(8);
    F64        = 0x0B, true,  false, None,    Some(16);
    String     = 0x0C, false, false, None,    None;
    Binary     = 0x0D, false, false, None,    None;
    Array      = 0x0E, false, false, None,    None;
    Object     = 0x0F, false, false, None,    None;
    PackedU8   = 0x10, false, true,  Some(1), None;
    PackedU16  = 0x11, false, true,  Some(2), None;
    PackedU32  = 0x12, false, true,  Some(4), None;
    PackedU64  = 0x13, false, true,  Some(8), None;
    PackedI8   = 0x14, false, true,  Some(1), None;
    PackedI16  = 0x15, false, true,  Some(2), None;
    PackedI32  = 0x16, false, true,  Some(4), None;
    PackedI64  = 0x17, false, true,  Some(8), None;
    PackedF32  = 0x18, false, true,  Some(4), None;
    PackedF64  = 0x19, false, true,  Some(8), None;
    BigList    = 0x1A, false, false, None,    None;
    CompressedString = 0x8C, false, false, None, None;
    CompressedBinary = 0x8D, false, false, None, None;
    CompressedArray  = 0x8E, false, false, None, None;
    CompressedObject = 0x8F, false, false, None, None;
);

impl ZooType {
    pub fn is_compressed(self) -> bool {
        (self as u8) & 0x80 != 0
    }

    pub fn uncompressed_type(self) -> Option<Self> {
        match self {
            Self::CompressedString => Some(Self::String),
            Self::CompressedBinary => Some(Self::Binary),
            Self::CompressedArray => Some(Self::Array),
            Self::CompressedObject => Some(Self::Object),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_u8_valid() {
        assert_eq!(ZooType::from_u8(0x00), Some(ZooType::Null));
        assert_eq!(ZooType::from_u8(0x01), Some(ZooType::Bool));
        assert_eq!(ZooType::from_u8(0x05), Some(ZooType::U64));
        assert_eq!(ZooType::from_u8(0x09), Some(ZooType::I64));
        assert_eq!(ZooType::from_u8(0x0B), Some(ZooType::F64));
        assert_eq!(ZooType::from_u8(0x0C), Some(ZooType::String));
        assert_eq!(ZooType::from_u8(0x0E), Some(ZooType::Array));
        assert_eq!(ZooType::from_u8(0x0F), Some(ZooType::Object));
        assert_eq!(ZooType::from_u8(0x13), Some(ZooType::PackedU64));
        assert_eq!(ZooType::from_u8(0x1A), Some(ZooType::BigList));
    }

    #[test]
    fn test_from_u8_invalid() {
        assert_eq!(ZooType::from_u8(0xFF), None);
        assert_eq!(ZooType::from_u8(0x20), None);
    }

    #[test]
    fn test_is_primitive() {
        assert!(ZooType::Null.is_primitive());
        assert!(ZooType::Bool.is_primitive());
        assert!(ZooType::U64.is_primitive());
        assert!(ZooType::I64.is_primitive());
        assert!(ZooType::F64.is_primitive());
        assert!(!ZooType::String.is_primitive());
        assert!(!ZooType::Array.is_primitive());
        assert!(!ZooType::Object.is_primitive());
        assert!(!ZooType::PackedU64.is_primitive());
    }

    #[test]
    fn test_is_packed() {
        assert!(!ZooType::U64.is_packed());
        assert!(ZooType::PackedU8.is_packed());
        assert!(ZooType::PackedU64.is_packed());
        assert!(ZooType::PackedF64.is_packed());
        assert!(!ZooType::Array.is_packed());
    }

    #[test]
    fn test_packed_element_size() {
        assert_eq!(ZooType::PackedU8.packed_element_size(), Some(1));
        assert_eq!(ZooType::PackedU16.packed_element_size(), Some(2));
        assert_eq!(ZooType::PackedU32.packed_element_size(), Some(4));
        assert_eq!(ZooType::PackedU64.packed_element_size(), Some(8));
        assert_eq!(ZooType::PackedF32.packed_element_size(), Some(4));
        assert_eq!(ZooType::PackedF64.packed_element_size(), Some(8));
        assert_eq!(ZooType::U64.packed_element_size(), None);
    }

    #[test]
    fn test_fixed_size() {
        assert_eq!(ZooType::Null.fixed_size(), Some(8));
        assert_eq!(ZooType::Bool.fixed_size(), Some(8));
        assert_eq!(ZooType::U32.fixed_size(), Some(8));
        assert_eq!(ZooType::U64.fixed_size(), Some(16));
        assert_eq!(ZooType::I64.fixed_size(), Some(16));
        assert_eq!(ZooType::F64.fixed_size(), Some(16));
        assert_eq!(ZooType::String.fixed_size(), None);
        assert_eq!(ZooType::Array.fixed_size(), None);
    }

    #[test]
    fn test_is_compressed() {
        assert!(!ZooType::String.is_compressed());
        assert!(ZooType::CompressedString.is_compressed());
        assert!(ZooType::CompressedBinary.is_compressed());
        assert!(ZooType::CompressedArray.is_compressed());
        assert!(ZooType::CompressedObject.is_compressed());
    }

    #[test]
    fn test_uncompressed_type() {
        assert_eq!(
            ZooType::CompressedString.uncompressed_type(),
            Some(ZooType::String)
        );
        assert_eq!(
            ZooType::CompressedBinary.uncompressed_type(),
            Some(ZooType::Binary)
        );
        assert_eq!(
            ZooType::CompressedArray.uncompressed_type(),
            Some(ZooType::Array)
        );
        assert_eq!(
            ZooType::CompressedObject.uncompressed_type(),
            Some(ZooType::Object)
        );
        assert_eq!(ZooType::String.uncompressed_type(), None);
    }
}
