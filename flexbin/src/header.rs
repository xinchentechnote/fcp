//! 12 字节固定协议头（design.md §6）。

use crate::{Error, Result};

pub const MAGIC: u16 = 0xF1E5;
pub const HEADER_SIZE: usize = 12;
pub const PROTOCOL_VERSION_MAJOR: u8 = 1;
pub const PROTOCOL_VERSION_MINOR: u8 = 0;

/// flags 位定义（design.md §6.5；bit0/bit2 为预留必须 0，bit5-15 必须为 0）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Flags(pub u16);

impl Flags {
    pub const SCHEMA_ID: u16 = 1 << 1;
    pub const CRC: u16 = 1 << 3;
    pub const FASTPATH: u16 = 1 << 4;

    /// bit1：存在 Optional Context（schema_id）
    #[inline]
    pub const fn schema_id(self) -> bool {
        self.0 & Self::SCHEMA_ID != 0
    }

    /// bit3：存在 CRC-32C Trailer
    #[inline]
    pub const fn crc(self) -> bool {
        self.0 & Self::CRC != 0
    }

    /// bit4：FastPath 模式
    #[inline]
    pub const fn fastpath(self) -> bool {
        self.0 & Self::FASTPATH != 0
    }

    /// 未知/预留位是否为 1（接收方必须拒绝）
    #[inline]
    pub const fn reserved_set(self) -> bool {
        self.0 & !(Self::SCHEMA_ID | Self::CRC | Self::FASTPATH) != 0
    }
}

/// FlexBin 协议头。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub version_major: u8,
    pub version_minor: u8,
    pub msg_type: u16,
    /// 覆盖 Optional Context + Body（不含 Header 与 Trailer，§6.4）
    pub body_length: u32,
    pub flags: Flags,
}

impl Default for Header {
    fn default() -> Self {
        Header {
            version_major: PROTOCOL_VERSION_MAJOR,
            version_minor: PROTOCOL_VERSION_MINOR,
            msg_type: 0,
            body_length: 0,
            flags: Flags(0),
        }
    }
}

impl Header {
    /// 编码到 `out[0..12]`（LE；magic 线序 E5 F1）。
    pub fn encode_into(&self, out: &mut [u8]) {
        out[0..2].copy_from_slice(&MAGIC.to_le_bytes());
        out[2] = self.version_major;
        out[3] = self.version_minor;
        out[4..6].copy_from_slice(&self.msg_type.to_le_bytes());
        out[6..10].copy_from_slice(&self.body_length.to_le_bytes());
        out[10..12].copy_from_slice(&self.flags.0.to_le_bytes());
    }

    /// 从 `buf[0..12]` 解码（校验 magic；flags 预留位校验见 `Frame::decode`）。
    pub fn decode(buf: &[u8]) -> Result<Self> {
        if buf.len() < HEADER_SIZE {
            return Err(Error::Truncated);
        }
        let magic = u16::from_le_bytes([buf[0], buf[1]]);
        if magic != MAGIC {
            return Err(Error::BadMagic(magic));
        }
        Ok(Header {
            version_major: buf[2],
            version_minor: buf[3],
            msg_type: u16::from_le_bytes([buf[4], buf[5]]),
            body_length: u32::from_le_bytes([buf[6], buf[7], buf[8], buf[9]]),
            flags: Flags(u16::from_le_bytes([buf[10], buf[11]])),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let h = Header {
            msg_type: 0x0040,
            body_length: 58,
            flags: Flags(Flags::SCHEMA_ID | Flags::FASTPATH),
            ..Default::default()
        };
        let mut buf = [0u8; 12];
        h.encode_into(&mut buf);
        // magic 线序 E5 F1
        assert_eq!(&buf[0..2], &[0xE5, 0xF1]);
        assert_eq!(Header::decode(&buf).unwrap(), h);
    }

    #[test]
    fn bad_magic() {
        let buf = [0u8; 12];
        assert_eq!(Header::decode(&buf), Err(Error::BadMagic(0)));
    }

    #[test]
    fn reserved_flags() {
        assert!(!Flags(0x001A).reserved_set()); // bit1|bit3|bit4 合法
        assert!(Flags(Flags::SCHEMA_ID | 0x0001).reserved_set()); // bit0 压缩预留
        assert!(Flags(Flags::SCHEMA_ID | 0x0004).reserved_set()); // bit2 Delta 预留
        assert!(Flags(0x8000).reserved_set());
    }
}
