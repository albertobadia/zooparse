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
