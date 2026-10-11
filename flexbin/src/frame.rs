//! 帧读写（design.md §4/§6/§7/§12）。
//!
//! 帧 = Header(12B) + [Optional Context(schema_id varint)] + Body + [Trailer(CRC-32C)]
//! `body_length` 覆盖 Context + Body；CRC 覆盖 Trailer 之前的全部字节。

use crate::crc::crc32c;
use crate::header::{Flags, Header, HEADER_SIZE};
use crate::limit::Limits;
use crate::{varint, Error, Result};

/// 解码后的帧借用视图。
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub header: Header,
    /// Optional Context 中的 schema_id（flags.bit1=1 时存在）
    pub schema_id: Option<u64>,
    /// 消息体（不含 Context 与 Trailer）
    pub body: &'a [u8],
}

impl<'a> Frame<'a> {
    /// 整帧解码（含 magic/预留位/长度/CRC 校验）。
    pub fn decode(buf: &'a [u8], limits: &Limits) -> Result<Self> {
        let h = Header::decode(buf)?;
        if h.flags.reserved_set() {
            return Err(Error::ReservedFlagBits(h.flags.0));
        }
        if h.body_length > limits.max_body {
            return Err(Error::BodyTooLarge {
                actual: h.body_length,
                max: limits.max_body,
            });
        }
        let body_end = HEADER_SIZE + h.body_length as usize;
        if buf.len() < body_end {
            return Err(Error::Truncated);
        }
        let mut pos = HEADER_SIZE;
        let schema_id = if h.flags.schema_id() {
            Some(varint::read(buf, &mut pos, limits.max_varint_bytes)?)
        } else {
            None
        };
        if pos > body_end {
            return Err(Error::Truncated);
        }
        if h.flags.crc() {
            if buf.len() < body_end + 4 {
                return Err(Error::Truncated);
            }
            let expected = u32::from_le_bytes([
                buf[body_end],
                buf[body_end + 1],
                buf[body_end + 2],
                buf[body_end + 3],
            ]);
            let actual = crc32c(&buf[..body_end]);
            if expected != actual {
                return Err(Error::CrcMismatch { expected, actual });
            }
        }
        Ok(Frame {
            header: h,
            schema_id,
            body: &buf[pos..body_end],
        })
    }

    /// 帧总长（12 + body_length + 4*CRC）。
    pub fn total_len(&self) -> usize {
        HEADER_SIZE + self.header.body_length as usize + if self.header.flags.crc() { 4 } else { 0 }
    }
}

/// 流式解码提示：缓冲区不足以解析头时返回 `None`；足够则返回整帧长度。
/// 魔数错误立即返回（供上层决定是否重同步/断开）。
pub fn frame_len(buf: &[u8]) -> Result<Option<usize>> {
    if buf.len() < HEADER_SIZE {
        return Ok(None);
    }
    let h = Header::decode(buf)?;
    if h.body_length > Limits::default().max_body {
        return Err(Error::BodyTooLarge {
            actual: h.body_length,
            max: Limits::default().max_body,
        });
    }
    Ok(Some(
        HEADER_SIZE + h.body_length as usize + if h.flags.crc() { 4 } else { 0 },
    ))
}

/// `start`/`finish` 组帧状态（Copy，不借用 out）。
#[derive(Clone, Copy)]
pub struct FrameStart {
    index: usize,
    msg_type: u16,
    flags: u16,
}

/// 开始组帧：写入 12B 头占位与 Optional Context，随后调用方追加消息体。
///
/// `extra_flags` 用于 FastPath 位等（bit4）；schema_id 存在时自动置 bit1。
pub fn start(
    out: &mut Vec<u8>,
    msg_type: u16,
    schema_id: Option<u64>,
    extra_flags: u16,
) -> FrameStart {
    let index = out.len();
    out.extend_from_slice(&[0u8; HEADER_SIZE]);
    let mut flags = extra_flags;
    if let Some(sid) = schema_id {
        flags |= Flags::SCHEMA_ID;
        varint::write(out, sid);
    }
    FrameStart {
        index,
        msg_type,
        flags,
    }
}

/// 完成组帧：按需追加 CRC Trailer 并回填 Header。
pub fn finish(out: &mut Vec<u8>, st: FrameStart, with_crc: bool) {
    let body_end = out.len();
    // 先回填完整 Header（含 CRC 位），再对最终字节计算 CRC——CRC 覆盖 Header+Context+Body
    let mut flags = st.flags;
    if with_crc {
        flags |= Flags::CRC;
    }
    let header = Header {
        msg_type: st.msg_type,
        body_length: (body_end - st.index - HEADER_SIZE) as u32,
        flags: Flags(flags),
        ..Default::default()
    };
    let mut hbuf = [0u8; HEADER_SIZE];
    header.encode_into(&mut hbuf);
    out[st.index..st.index + HEADER_SIZE].copy_from_slice(&hbuf);
    if with_crc {
        let c = crc32c(&out[st.index..body_end]);
        out.extend_from_slice(&c.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::header::{Flags, MAGIC, PROTOCOL_VERSION_MAJOR};

    fn build_frame(msg_type: u16, sid: Option<u64>, body: &[u8], crc: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let st = start(&mut out, msg_type, sid, 0);
        out.extend_from_slice(body);
        finish(&mut out, st, crc);
        out
    }

    #[test]
    fn frame_roundtrip_no_crc() {
        let body = [0xAAu8, 0xBB, 0xCC];
        let out = build_frame(0x0046, None, &body, false);
        assert_eq!(out.len(), 15);
        let lim = Limits::default();
        let f = Frame::decode(&out, &lim).unwrap();
        assert_eq!(f.header.msg_type, 0x0046);
        assert_eq!(f.schema_id, None);
        assert_eq!(f.body, &body);
        assert_eq!(f.total_len(), out.len());
    }

    #[test]
    fn frame_roundtrip_with_sid_and_crc() {
        let out = build_frame(0x0040, Some(0x0101), &[1, 2, 3, 4], true);
        let lim = Limits::default();
        let f = Frame::decode(&out, &lim).unwrap();
        assert_eq!(f.schema_id, Some(0x0101));
        assert_eq!(f.body, &[1, 2, 3, 4]);
        assert_eq!(f.total_len(), out.len());
        // 篡改一个字节 → CRC 失败
        let mut bad = out.clone();
        bad[13] ^= 0xFF;
        assert!(matches!(
            Frame::decode(&bad, &lim),
            Err(Error::CrcMismatch { .. })
        ));
    }

    #[test]
    fn body_length_covers_context() {
        // body_length = context(2B varint 0x0101) + body(2B)
        let out = build_frame(0x0040, Some(0x0101), &[0xEE, 0xFF], false);
        assert_eq!(u32::from_le_bytes([out[6], out[7], out[8], out[9]]), 4);
    }

    #[test]
    fn rejects_reserved_flag() {
        let mut out = build_frame(0x0046, None, &[], false);
        out[10] |= 0x01; // bit0 预留
        let lim = Limits::default();
        assert!(matches!(
            Frame::decode(&out, &lim),
            Err(Error::ReservedFlagBits(_))
        ));
    }

    #[test]
    fn frame_len_hint() {
        let out = build_frame(0x0046, None, &[1, 2, 3], true);
        assert_eq!(frame_len(&out[..5]).unwrap(), None);
        assert_eq!(frame_len(&out).unwrap(), Some(out.len()));
        let mut bad = out.clone();
        bad[0] = 0x00;
        assert!(matches!(frame_len(&bad), Err(Error::BadMagic(_))));
    }

    #[test]
    fn wire_magic_order() {
        let out = build_frame(0x0046, None, &[], false);
        assert_eq!(&out[0..2], &[0xE5, 0xF1]); // 0xF1E5 LE 线序
        assert_eq!(out[2], PROTOCOL_VERSION_MAJOR);
        assert_eq!(u16::from_le_bytes([out[0], out[1]]), MAGIC);
        assert_eq!(Flags(0), Flags(0));
    }
}
