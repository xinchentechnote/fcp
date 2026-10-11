//! 线型（WireType）与结构性跳过规则（design.md §9）。
//!
//! * `0x01-0x0E`：定长类型，集合**永久封闭**
//! * `0x0F-0x7F`：永久保留，出现即协议错误
//! * `0x80-0xFF`：变长类型，一律 `varint length` 自描述——未知类型可凭 length 跳过

/// FlexBin 类型标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WireType {
    Bool,
    Char,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
    /// 9 字节：i64 mantissa + i8 scale
    Decimal,
    /// 8 字节：i64 UTC 纳秒
    Timestamp,
    StringUtf8,
    Bytes,
    Object,
    Array,
    Map,
}

impl WireType {
    #[inline]
    pub const fn id(self) -> u8 {
        match self {
            WireType::Bool => 0x01,
            WireType::Char => 0x02,
            WireType::I8 => 0x03,
            WireType::U8 => 0x04,
            WireType::I16 => 0x05,
            WireType::U16 => 0x06,
            WireType::I32 => 0x07,
            WireType::U32 => 0x08,
            WireType::I64 => 0x09,
            WireType::U64 => 0x0A,
            WireType::F32 => 0x0B,
            WireType::F64 => 0x0C,
            WireType::Decimal => 0x0D,
            WireType::Timestamp => 0x0E,
            WireType::StringUtf8 => 0x81,
            WireType::Bytes => 0x82,
            WireType::Object => 0x83,
            WireType::Array => 0x84,
            WireType::Map => 0x85,
        }
    }

    #[inline]
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            0x01 => Some(WireType::Bool),
            0x02 => Some(WireType::Char),
            0x03 => Some(WireType::I8),
            0x04 => Some(WireType::U8),
            0x05 => Some(WireType::I16),
            0x06 => Some(WireType::U16),
            0x07 => Some(WireType::I32),
            0x08 => Some(WireType::U32),
            0x09 => Some(WireType::I64),
            0x0A => Some(WireType::U64),
            0x0B => Some(WireType::F32),
            0x0C => Some(WireType::F64),
            0x0D => Some(WireType::Decimal),
            0x0E => Some(WireType::Timestamp),
            0x81 => Some(WireType::StringUtf8),
            0x82 => Some(WireType::Bytes),
            0x83 => Some(WireType::Object),
            0x84 => Some(WireType::Array),
            0x85 => Some(WireType::Map),
            _ => None,
        }
    }

    /// 定长类型的字节数；变长类型返回 `None`。
    #[inline]
    pub const fn fixed_size(self) -> Option<u8> {
        match self {
            WireType::Bool | WireType::Char | WireType::I8 | WireType::U8 => Some(1),
            WireType::I16 | WireType::U16 => Some(2),
            WireType::I32 | WireType::U32 | WireType::F32 => Some(4),
            WireType::I64 | WireType::U64 | WireType::F64 | WireType::Timestamp => Some(8),
            WireType::Decimal => Some(9),
            _ => None,
        }
    }

    #[inline]
    pub const fn is_variable(self) -> bool {
        self.fixed_size().is_none()
    }
}

/// 按 type ID 判定定长尺寸（0x01-0x0E 之外的定长区间一律非法，返回 `None`）。
#[inline]
pub const fn fixed_size_id(id: u8) -> Option<u8> {
    match id {
        0x01..=0x04 => Some(1),
        0x05 | 0x06 => Some(2),
        0x07 | 0x08 | 0x0B => Some(4),
        0x09 | 0x0A | 0x0C | 0x0E => Some(8),
        0x0D => Some(9),
        _ => None,
    }
}

/// 变长类型判定（结构性规则：`>= 0x80` 即变长，无论是否已注册）。
#[inline]
pub const fn is_variable_id(id: u8) -> bool {
    id >= 0x80
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_fixed_set() {
        for id in 0x01..=0x0Eu8 {
            assert!(fixed_size_id(id).is_some(), "0x{id:02X} 应为定长");
            assert!(WireType::from_id(id).is_some());
        }
        // 永久保留区
        for id in 0x0F..=0x7Fu8 {
            assert!(fixed_size_id(id).is_none());
            assert!(WireType::from_id(id).is_none());
            assert!(!is_variable_id(id));
        }
        // 变长区：已注册与未来类型全部自描述
        for id in 0x80..=0xFFu8 {
            assert!(is_variable_id(id));
        }
    }

    #[test]
    fn id_roundtrip() {
        for id in 0x01..=0x0Eu8 {
            let w = WireType::from_id(id).unwrap();
            assert_eq!(w.id(), id);
            assert_eq!(w.fixed_size(), fixed_size_id(id));
        }
        for id in [0x81u8, 0x82, 0x83, 0x84, 0x85, 0x86, 0xFF] {
            let w = WireType::from_id(id);
            assert!(w.is_none_or(|t| t.is_variable()), "0x{id:02X}");
        }
    }
}
