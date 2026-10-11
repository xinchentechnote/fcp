//! LEB128 varint（design.md §5）。
//!
//! 规范化：发送方必须输出最短编码；接收方拒绝超过上限或非最短（overlong）的 varint。

use crate::{Error, Result};

/// 追加写入最短 LEB128 编码。
#[inline]
pub fn write(out: &mut Vec<u8>, mut v: u64) {
    loop {
        if v < 0x80 {
            out.push(v as u8);
            return;
        }
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
}

/// 最短编码的字节数。
#[inline]
pub const fn len_of(mut v: u64) -> usize {
    let mut n = 1;
    while v >= 0x80 {
        v >>= 7;
        n += 1;
    }
    n
}

/// 从 `buf[*pos]` 起读取 varint，推进 `pos`。
///
/// 错误：`Truncated`（越界）、`VarintTooLong`（超上限或第 N 字节仍有延续位）、
/// `VarintOverflow`（数值超出 u64）、`OverlongVarint`（多字节编码末字节为 0）。
pub fn read(buf: &[u8], pos: &mut usize, max_bytes: u8) -> Result<u64> {
    let mut result: u64 = 0;
    let mut shift: u32 = 0;
    let mut count: u8 = 0;
    loop {
        let b = *buf.get(*pos).ok_or(Error::Truncated)?;
        *pos += 1;
        count += 1;
        if count > max_bytes {
            return Err(Error::VarintTooLong);
        }
        let low = (b & 0x7F) as u64;
        if shift == 63 && low > 1 {
            return Err(Error::VarintOverflow);
        }
        result |= low << shift;
        if b & 0x80 == 0 {
            // 最短编码规则：多字节序列的末字节不得为 0
            if count > 1 && b == 0 {
                return Err(Error::OverlongVarint);
            }
            return Ok(result);
        }
        if count == max_bytes {
            return Err(Error::VarintTooLong);
        }
        shift += 7;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rt(v: u64) {
        let mut buf = Vec::new();
        write(&mut buf, v);
        assert_eq!(buf.len(), len_of(v));
        let mut pos = 0;
        assert_eq!(read(&buf, &mut pos, 10).unwrap(), v);
        assert_eq!(pos, buf.len());
    }

    #[test]
    fn roundtrip() {
        for v in [
            0u64,
            1,
            127,
            128,
            129,
            300,
            0x0101,
            u32::MAX as u64,
            u64::MAX,
        ] {
            rt(v);
        }
    }

    #[test]
    fn rejects_overlong() {
        // 0x81 0x00 编码值 1，非最短
        let buf = [0x81, 0x00];
        let mut pos = 0;
        assert_eq!(read(&buf, &mut pos, 10), Err(Error::OverlongVarint));
    }

    #[test]
    fn rejects_too_long() {
        let buf = [0x80u8; 11];
        let mut pos = 0;
        assert_eq!(read(&buf, &mut pos, 10), Err(Error::VarintTooLong));
    }

    #[test]
    fn rejects_overflow() {
        // 第 10 字节低 7 位 > 1 → 超出 u64
        let buf = [
            0xFFu8,
            0xFF,
            0xFF,
            0xFF,
            0xFF,
            0xFF,
            0xFF,
            0xFF,
            0xFF,
            0x7F & 0b1111_1110 | 0x02,
        ];
        let mut pos = 0;
        assert_eq!(read(&buf, &mut pos, 10), Err(Error::VarintOverflow));
    }

    #[test]
    fn truncated() {
        let buf = [0x81];
        let mut pos = 0;
        assert_eq!(read(&buf, &mut pos, 10), Err(Error::Truncated));
    }
}
