//! FastPath 模式读写器（design.md §11）。
//!
//! 体结构：`u16 block_length, u16 schema_version, u32 presence_bitmap, 字段区（含填充）`。
//! Writer 起笔预留 8B 前缀，optional 字段登记 bitmap 位，`finish` 同缓冲回填前缀。

use crate::types::{Decimal, Timestamp};
use crate::{Error, Result};

/// FastPath 前缀长度（block_length + schema_version + bitmap 4B）。
pub const FP_PREFIX_SIZE: usize = 8;

// ---------------------------------------------------------------- Writer

/// FastPath 定长布局写入器（追加式）。
pub struct FpWriter<'a> {
    out: &'a mut Vec<u8>,
    start: usize,
    bitmap: u32,
}

impl<'a> FpWriter<'a> {
    /// 开始写入：在 `out` 末尾预留 8B 前缀（记录起始偏移，支持前有帧头/上下文的复用缓冲）。
    pub fn new(out: &'a mut Vec<u8>) -> Self {
        let start = out.len();
        out.extend_from_slice(&[0u8; FP_PREFIX_SIZE]);
        FpWriter {
            out,
            start,
            bitmap: 0,
        }
    }

    #[inline]
    fn put(&mut self, bytes: &[u8]) {
        self.out.extend_from_slice(bytes);
    }

    fn set_bit(&mut self, bit: u8) {
        debug_assert!(bit < 32);
        self.bitmap |= 1u32 << bit;
    }

    pub fn u8(&mut self, v: u8) {
        self.put(&[v]);
    }
    pub fn i8(&mut self, v: i8) {
        self.put(&[v as u8]);
    }
    pub fn u16(&mut self, v: u16) {
        self.put(&v.to_le_bytes());
    }
    pub fn i16(&mut self, v: i16) {
        self.put(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.put(&v.to_le_bytes());
    }
    pub fn i32(&mut self, v: i32) {
        self.put(&v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.put(&v.to_le_bytes());
    }
    pub fn i64(&mut self, v: i64) {
        self.put(&v.to_le_bytes());
    }
    pub fn f64(&mut self, v: f64) {
        self.put(&v.to_le_bytes());
    }
    pub fn decimal(&mut self, v: &Decimal) {
        self.put(&v.mantissa.to_le_bytes());
        self.put(&[v.scale as u8]);
    }
    pub fn timestamp(&mut self, v: Timestamp) {
        self.put(&v.0.to_le_bytes());
    }

    /// 填充 n 字节 0（§11.4：填充必须写 0）。
    pub fn pad(&mut self, n: usize) {
        self.put(&vec![0u8; n]);
    }

    // optional 字段：在场写值并登记 bitmap 位；缺失保留字节写 0

    pub fn u8_opt(&mut self, bit: u8, v: Option<u8>) {
        match v {
            Some(x) => {
                self.set_bit(bit);
                self.u8(x);
            }
            None => self.u8(0),
        }
    }

    pub fn u16_opt(&mut self, bit: u8, v: Option<u16>) {
        match v {
            Some(x) => {
                self.set_bit(bit);
                self.u16(x);
            }
            None => self.u16(0),
        }
    }

    pub fn u64_opt(&mut self, bit: u8, v: Option<u64>) {
        match v {
            Some(x) => {
                self.set_bit(bit);
                self.u64(x);
            }
            None => self.u64(0),
        }
    }

    pub fn i64_opt(&mut self, bit: u8, v: Option<i64>) {
        self.u64_opt(bit, v.map(|x| x as u64));
    }

    /// 回填前缀并结束。`block_length = finish 时已写字节数 - 8`。
    pub fn finish(self, schema_version: u16) {
        let block_length = self.out.len() - self.start - FP_PREFIX_SIZE;
        debug_assert!(block_length <= u16::MAX as usize, "block_length 超出 u16");
        let s = self.start;
        let out = self.out;
        out[s..s + 2].copy_from_slice(&(block_length as u16).to_le_bytes());
        out[s + 2..s + 4].copy_from_slice(&schema_version.to_le_bytes());
        out[s + 4..s + 8].copy_from_slice(&self.bitmap.to_le_bytes());
    }
}

// ---------------------------------------------------------------- Reader

/// FastPath 读取器：读取边界为 `min(buf.len(), 8 + block_length)`（§11.5 截断语义）。
pub struct FpReader<'a> {
    buf: &'a [u8],
    pos: usize,
    limit: usize,
    block_length: u16,
    schema_version: u16,
    bitmap: u32,
}

impl<'a> FpReader<'a> {
    /// 解析前缀。`block_length` 以消息自带值为准（尾部追加字段对旧读者表现为多余尾字节）。
    pub fn new(buf: &'a [u8]) -> Result<Self> {
        if buf.len() < FP_PREFIX_SIZE {
            return Err(Error::Truncated);
        }
        let block_length = u16::from_le_bytes([buf[0], buf[1]]);
        let schema_version = u16::from_le_bytes([buf[2], buf[3]]);
        let bitmap = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let limit = FP_PREFIX_SIZE + block_length as usize;
        if limit > buf.len() {
            return Err(Error::Truncated);
        }
        Ok(FpReader {
            buf,
            pos: FP_PREFIX_SIZE,
            limit,
            block_length,
            schema_version,
            bitmap,
        })
    }

    pub fn block_length(&self) -> u16 {
        self.block_length
    }

    pub fn schema_version(&self) -> u16 {
        self.schema_version
    }

    /// presence bitmap 原始值（容量按 4 字节冻结）。
    pub fn bitmap(&self) -> u32 {
        self.bitmap
    }

    #[inline]
    pub fn bitmap_bit(&self, bit: u8) -> bool {
        self.bitmap & (1u32 << bit) != 0
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos + n;
        if end > self.limit {
            // 声明的 block_length 小于读取需求（对端为更旧版本）
            let need = ((self.pos + n) - FP_PREFIX_SIZE) as u16;
            return Err(Error::BlockLengthTooSmall {
                got: self.block_length,
                need,
            });
        }
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn i8(&mut self) -> Result<i8> {
        Ok(self.take(1)?[0] as i8)
    }
    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn f64(&mut self) -> Result<f64> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn decimal(&mut self) -> Result<Decimal> {
        let s = self.take(9)?;
        Ok(Decimal {
            mantissa: i64::from_le_bytes(s[0..8].try_into().unwrap()),
            scale: s[8] as i8,
        })
    }
    pub fn timestamp(&mut self) -> Result<Timestamp> {
        Ok(Timestamp(self.i64()?))
    }

    /// 读取 n 字节填充并校验为 0（§11.4）。
    pub fn pad(&mut self, n: usize) -> Result<()> {
        let s = self.take(n)?;
        if s.iter().any(|&b| b != 0) {
            return Err(Error::DirtyPadding);
        }
        Ok(())
    }

    /// 剩余可读字节数（含未读填充）。
    pub fn remaining(&self) -> usize {
        self.limit - self.pos
    }

    // optional 字段读取：bitmap 位驱动；缺失时保留字节被跳过（值不校验）

    pub fn u8_opt(&mut self, bit: u8) -> Result<Option<u8>> {
        if self.bitmap_bit(bit) {
            Ok(Some(self.u8()?))
        } else {
            self.take(1)?;
            Ok(None)
        }
    }

    pub fn u16_opt(&mut self, bit: u8) -> Result<Option<u16>> {
        if self.bitmap_bit(bit) {
            Ok(Some(self.u16()?))
        } else {
            self.take(2)?;
            Ok(None)
        }
    }

    pub fn u64_opt(&mut self, bit: u8) -> Result<Option<u64>> {
        if self.bitmap_bit(bit) {
            Ok(Some(self.u64()?))
        } else {
            self.take(8)?;
            Ok(None)
        }
    }

    pub fn i64_opt(&mut self, bit: u8) -> Result<Option<i64>> {
        Ok(self.u64_opt(bit)?.map(|v| v as i64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_roundtrip() {
        let mut buf = Vec::new();
        let mut w = FpWriter::new(&mut buf);
        w.u64(1);
        w.u8_opt(0, Some(7));
        w.u8_opt(1, None);
        w.pad(6);
        w.finish(3);
        assert_eq!(buf.len(), 8 + 16);

        let mut r = FpReader::new(&buf).unwrap();
        assert_eq!(r.block_length(), 16);
        assert_eq!(r.schema_version(), 3);
        assert!(r.bitmap_bit(0) && !r.bitmap_bit(1));
        assert_eq!(r.u64().unwrap(), 1);
        assert_eq!(r.u8_opt(0).unwrap(), Some(7));
        assert_eq!(r.u8_opt(1).unwrap(), None);
        r.pad(6).unwrap();
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn dirty_padding_rejected() {
        let mut buf = Vec::new();
        let mut w = FpWriter::new(&mut buf);
        w.u64(5);
        w.pad(3);
        w.finish(1);
        let last = buf.len() - 1;
        buf[last] = 0xFF; // 弄脏填充
        let mut r = FpReader::new(&buf).unwrap();
        assert_eq!(r.u64().unwrap(), 5);
        assert_eq!(r.pad(3), Err(Error::DirtyPadding));
    }

    #[test]
    fn tail_append_tolerated() {
        // 发送方尾部追加了 8 字节（新版本字段）：旧读者按自身布局读取，多余尾字节忽略
        let mut buf = Vec::new();
        let mut w = FpWriter::new(&mut buf);
        w.u64(42);
        w.finish(1);
        buf.extend_from_slice(&[0xAA; 8]); // 模拟追加字段
                                           // 发送方为新版本：block_length 覆盖追加区
        buf[0..2].copy_from_slice(&16u16.to_le_bytes());
        let mut r = FpReader::new(&buf).unwrap();
        assert_eq!(r.u64().unwrap(), 42);
        assert_eq!(r.remaining(), 8); // 追加部分可读但本端 schema 不读
    }

    #[test]
    fn block_too_small_detected() {
        let mut buf = Vec::new();
        let mut w = FpWriter::new(&mut buf);
        w.u64(1);
        w.u64(2);
        w.finish(1);
        // 截短为仅 1 个 u64 的布局
        let mut small = buf[..8 + 8].to_vec();
        small[0..2].copy_from_slice(&8u16.to_le_bytes());
        let mut r = FpReader::new(&small).unwrap();
        assert_eq!(r.u64().unwrap(), 1);
        assert!(matches!(r.u64(), Err(Error::BlockLengthTooSmall { .. })));
    }

    #[test]
    fn truncated_prefix() {
        assert!(matches!(FpReader::new(&[0u8; 7]), Err(Error::Truncated)));
    }
}
