//! TLV 模式读写器（design.md §8-§10）。
//!
//! 字段统一布局：`varint tag, u8 type, [变长类型] varint length, value`。
//! 跳过规则是结构性的（§9.2）：定长查封闭表，变长一律凭 length——未知字段可 O(1) 跳过。

use crate::limit::Limits;
use crate::types::{Decimal, Timestamp};
use crate::wire::{fixed_size_id, WireType};
use crate::{varint, Error, Result};

// ---------------------------------------------------------------- Reader

/// TLV 字段集合读取器。
pub struct TlvReader<'a> {
    buf: &'a [u8],
    pos: usize,
    depth: u8,
    limits: Limits,
    /// 当前字段（已读 tag/type 头、值未消费）的线型 ID
    pending: Option<u8>,
    fields_seen: u32,
}

impl<'a> TlvReader<'a> {
    pub fn new(buf: &'a [u8], limits: &Limits) -> Self {
        TlvReader {
            buf,
            pos: 0,
            depth: 0,
            limits: *limits,
            pending: None,
            fields_seen: 0,
        }
    }

    fn nested(buf: &'a [u8], depth: u8, limits: Limits) -> Self {
        TlvReader {
            buf,
            pos: 0,
            depth,
            limits,
            pending: None,
            fields_seen: 0,
        }
    }

    /// 当前限制副本（供嵌套子读取器构造）。
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// 读取下一字段头，返回 `(tag, wire_id)`；值由随后类型化读取或 `skip` 消费。
    /// 上一字段未消费的值将被自动跳过。
    pub fn next_field(&mut self) -> Result<Option<(u64, u8)>> {
        if self.pending.is_some() {
            self.skip()?;
        }
        if self.pos >= self.buf.len() {
            return Ok(None);
        }
        let tag = varint::read(self.buf, &mut self.pos, self.limits.max_varint_bytes)?;
        let wire = *self.buf.get(self.pos).ok_or(Error::Truncated)?;
        self.pos += 1;
        // 定长区间永久封闭：0x00 与 0x0F-0x7F 非法；变长区间（>=0x80）任意 ID 均可凭 length 跳过
        if wire == 0 || (0x0F..=0x7F).contains(&wire) {
            return Err(Error::ReservedType(wire));
        }
        self.fields_seen += 1;
        if self.fields_seen > self.limits.max_fields {
            return Err(Error::FieldLimitExceeded);
        }
        self.pending = Some(wire);
        Ok(Some((tag, wire)))
    }

    fn expect(&mut self, expected: u8) -> Result<()> {
        match self.pending {
            Some(w) if w == expected => Ok(()),
            Some(w) => Err(Error::UnexpectedWireType {
                expected,
                actual: w,
            }),
            None => Err(Error::NoPendingField),
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        self.pending = None;
        let end = self.pos.checked_add(n).ok_or(Error::Truncated)?;
        let s = self.buf.get(self.pos..end).ok_or(Error::Truncated)?;
        self.pos = end;
        Ok(s)
    }

    fn take_var(&mut self) -> Result<&'a [u8]> {
        let n = varint::read(self.buf, &mut self.pos, self.limits.max_varint_bytes)? as usize;
        self.take(n)
    }

    /// 跳过当前字段值（按线型类别，未知变长类型同样可跳）。
    pub fn skip(&mut self) -> Result<()> {
        let w = self.pending.ok_or(Error::NoPendingField)?;
        if let Some(sz) = fixed_size_id(w) {
            self.take(sz as usize)?;
        } else {
            self.take_var()?;
        }
        Ok(())
    }

    // ---------- 定长类型化读取（严格校验线型） ----------

    pub fn read_bool(&mut self) -> Result<bool> {
        self.expect(WireType::Bool.id())?;
        let b = self.take(1)?[0];
        match b {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::NonCanonicalBool(b)),
        }
    }

    pub fn read_char(&mut self) -> Result<u8> {
        self.expect(WireType::Char.id())?;
        Ok(self.take(1)?[0])
    }

    pub fn read_i8(&mut self) -> Result<i8> {
        self.expect(WireType::I8.id())?;
        Ok(self.take(1)?[0] as i8)
    }

    pub fn read_u8(&mut self) -> Result<u8> {
        self.expect(WireType::U8.id())?;
        Ok(self.take(1)?[0])
    }

    pub fn read_i16(&mut self) -> Result<i16> {
        self.expect(WireType::I16.id())?;
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn read_u16(&mut self) -> Result<u16> {
        self.expect(WireType::U16.id())?;
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn read_i32(&mut self) -> Result<i32> {
        self.expect(WireType::I32.id())?;
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn read_u32(&mut self) -> Result<u32> {
        self.expect(WireType::U32.id())?;
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn read_i64(&mut self) -> Result<i64> {
        self.expect(WireType::I64.id())?;
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    pub fn read_u64(&mut self) -> Result<u64> {
        self.expect(WireType::U64.id())?;
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    pub fn read_f32(&mut self) -> Result<f32> {
        self.expect(WireType::F32.id())?;
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn read_f64(&mut self) -> Result<f64> {
        self.expect(WireType::F64.id())?;
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    pub fn read_decimal(&mut self) -> Result<Decimal> {
        self.expect(WireType::Decimal.id())?;
        let s = self.take(9)?;
        Ok(Decimal {
            mantissa: i64::from_le_bytes(s[0..8].try_into().unwrap()),
            scale: s[8] as i8,
        })
    }

    pub fn read_timestamp(&mut self) -> Result<Timestamp> {
        self.expect(WireType::Timestamp.id())?;
        Ok(Timestamp(i64::from_le_bytes(
            self.take(8)?.try_into().unwrap(),
        )))
    }

    // ---------- 变长类型化读取 ----------

    pub fn read_utf8(&mut self) -> Result<&'a str> {
        self.expect(WireType::StringUtf8.id())?;
        let s = self.take_var()?;
        core::str::from_utf8(s).map_err(|_| Error::InvalidUtf8)
    }

    pub fn read_bytes(&mut self) -> Result<&'a [u8]> {
        self.expect(WireType::Bytes.id())?;
        self.take_var()
    }

    /// 读取 OBJECT 字段，返回其 payload 的嵌套读取器（深度 +1）。
    pub fn read_object(&mut self) -> Result<TlvReader<'a>> {
        self.expect(WireType::Object.id())?;
        let payload = self.take_var()?;
        let depth = self.depth + 1;
        if depth > self.limits.max_depth {
            return Err(Error::DepthLimitExceeded(self.limits.max_depth));
        }
        Ok(TlvReader::nested(payload, depth, self.limits))
    }

    /// 读取 ARRAY 字段，返回元素读取器。
    pub fn read_array(&mut self) -> Result<ArrayReader<'a>> {
        self.expect(WireType::Array.id())?;
        let payload = self.take_var()?;
        ArrayReader::new(payload, self.depth + 1, self.limits)
    }
}

// ---------------------------------------------------------------- Array

/// ARRAY 元素读取器（§10.2：变长元素逐个 length 前缀；定长元素裸排）。
pub struct ArrayReader<'a> {
    payload: &'a [u8],
    pos: usize,
    elem_wire: u8,
    remaining: u32,
    limits: Limits,
}

impl<'a> ArrayReader<'a> {
    fn new(payload: &'a [u8], depth: u8, limits: Limits) -> Result<Self> {
        if depth > limits.max_depth {
            return Err(Error::DepthLimitExceeded(limits.max_depth));
        }
        let mut pos = 0;
        let elem_wire = *payload.get(pos).ok_or(Error::Truncated)?;
        pos += 1;
        let count = varint::read(payload, &mut pos, limits.max_varint_bytes)? as u32;
        if count > limits.max_count {
            return Err(Error::CountLimitExceeded);
        }
        Ok(ArrayReader {
            payload,
            pos,
            elem_wire,
            remaining: count,
            limits,
        })
    }

    pub fn elem_wire(&self) -> u8 {
        self.elem_wire
    }

    pub fn remaining(&self) -> u32 {
        self.remaining
    }

    /// 返回下一元素的字节切片；结束返回 `None`。
    pub fn next_element(&mut self) -> Result<Option<&'a [u8]>> {
        if self.remaining == 0 {
            return Ok(None);
        }
        self.remaining -= 1;
        if let Some(sz) = fixed_size_id(self.elem_wire) {
            let end = self.pos + sz as usize;
            let s = self.payload.get(self.pos..end).ok_or(Error::Truncated)?;
            self.pos = end;
            Ok(Some(s))
        } else {
            let n =
                varint::read(self.payload, &mut self.pos, self.limits.max_varint_bytes)? as usize;
            let end = self.pos + n;
            let s = self.payload.get(self.pos..end).ok_or(Error::Truncated)?;
            self.pos = end;
            Ok(Some(s))
        }
    }
}

// ---------------------------------------------------------------- Writer

/// TLV 字段写入器（追加式；嵌套复合在 scratch 中构建后带总长度发射——§10）。
pub struct TlvWriter<'a> {
    out: &'a mut Vec<u8>,
}

impl<'a> TlvWriter<'a> {
    pub fn new(out: &'a mut Vec<u8>) -> Self {
        TlvWriter { out }
    }

    fn hdr(&mut self, tag: u64, wire: u8) {
        varint::write(self.out, tag);
        self.out.push(wire);
    }

    fn emit_var(&mut self, tag: u64, wire: u8, payload: &[u8]) {
        self.hdr(tag, wire);
        varint::write(self.out, payload.len() as u64);
        self.out.extend_from_slice(payload);
    }

    pub fn bool(&mut self, tag: u64, v: bool) {
        self.hdr(tag, WireType::Bool.id());
        self.out.push(v as u8);
    }

    pub fn i8(&mut self, tag: u64, v: i8) {
        self.hdr(tag, WireType::I8.id());
        self.out.push(v as u8);
    }

    pub fn u8(&mut self, tag: u64, v: u8) {
        self.hdr(tag, WireType::U8.id());
        self.out.push(v);
    }

    pub fn i16(&mut self, tag: u64, v: i16) {
        self.hdr(tag, WireType::I16.id());
        self.out.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u16(&mut self, tag: u64, v: u16) {
        self.hdr(tag, WireType::U16.id());
        self.out.extend_from_slice(&v.to_le_bytes());
    }

    pub fn i32(&mut self, tag: u64, v: i32) {
        self.hdr(tag, WireType::I32.id());
        self.out.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u32(&mut self, tag: u64, v: u32) {
        self.hdr(tag, WireType::U32.id());
        self.out.extend_from_slice(&v.to_le_bytes());
    }

    pub fn i64(&mut self, tag: u64, v: i64) {
        self.hdr(tag, WireType::I64.id());
        self.out.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u64(&mut self, tag: u64, v: u64) {
        self.hdr(tag, WireType::U64.id());
        self.out.extend_from_slice(&v.to_le_bytes());
    }

    pub fn f32(&mut self, tag: u64, v: f32) {
        self.hdr(tag, WireType::F32.id());
        self.out.extend_from_slice(&v.to_le_bytes());
    }

    pub fn f64(&mut self, tag: u64, v: f64) {
        self.hdr(tag, WireType::F64.id());
        self.out.extend_from_slice(&v.to_le_bytes());
    }

    pub fn decimal(&mut self, tag: u64, v: &Decimal) {
        self.hdr(tag, WireType::Decimal.id());
        self.out.extend_from_slice(&v.mantissa.to_le_bytes());
        self.out.push(v.scale as u8);
    }

    pub fn timestamp(&mut self, tag: u64, v: Timestamp) {
        self.hdr(tag, WireType::Timestamp.id());
        self.out.extend_from_slice(&v.0.to_le_bytes());
    }

    pub fn utf8(&mut self, tag: u64, v: &str) {
        self.emit_var(tag, WireType::StringUtf8.id(), v.as_bytes());
    }

    pub fn bytes(&mut self, tag: u64, v: &[u8]) {
        self.emit_var(tag, WireType::Bytes.id(), v);
    }

    /// 写入 OBJECT 字段：`f` 内写嵌套字段（总长度自动回填）。
    pub fn object(&mut self, tag: u64, f: impl FnOnce(&mut TlvWriter<'_>)) {
        let mut scratch = Vec::new();
        f(&mut TlvWriter::new(&mut scratch));
        self.emit_var(tag, WireType::Object.id(), &scratch);
    }

    /// 写入 ARRAY<OBJECT> 字段（§10.2：element_type + count + 逐元素长度前缀）。
    pub fn array_objects(
        &mut self,
        tag: u64,
        n: usize,
        mut f: impl FnMut(usize, &mut TlvWriter<'_>),
    ) {
        let mut payload = Vec::new();
        payload.push(WireType::Object.id());
        varint::write(&mut payload, n as u64);
        for i in 0..n {
            let mut elem = Vec::new();
            f(i, &mut TlvWriter::new(&mut elem));
            varint::write(&mut payload, elem.len() as u64);
            payload.extend_from_slice(&elem);
        }
        self.emit_var(tag, WireType::Array.id(), &payload);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::WireType;

    fn lim() -> Limits {
        Limits::default()
    }

    #[test]
    fn field_roundtrip() {
        let mut buf = Vec::new();
        let mut w = TlvWriter::new(&mut buf);
        w.u8(3, 1);
        w.u64(4, 1000);
        w.decimal(5, &Decimal::new(170055, -2));
        w.utf8(6, "AAPL");
        w.timestamp(7, Timestamp(1234567890));

        let mut r = TlvReader::new(&buf, &lim());
        assert_eq!(r.next_field().unwrap(), Some((3, WireType::U8.id())));
        assert_eq!(r.read_u8().unwrap(), 1);
        assert_eq!(r.next_field().unwrap(), Some((4, WireType::U64.id())));
        assert_eq!(r.read_u64().unwrap(), 1000);
        assert_eq!(r.next_field().unwrap(), Some((5, WireType::Decimal.id())));
        assert_eq!(r.read_decimal().unwrap(), Decimal::new(170055, -2));
        assert_eq!(
            r.next_field().unwrap(),
            Some((6, WireType::StringUtf8.id()))
        );
        assert_eq!(r.read_utf8().unwrap(), "AAPL");
        assert_eq!(r.next_field().unwrap(), Some((7, WireType::Timestamp.id())));
        assert_eq!(r.read_timestamp().unwrap(), Timestamp(1234567890));
        assert_eq!(r.next_field().unwrap(), None);
    }

    #[test]
    fn unknown_variable_type_skippable() {
        // 未知变长类型 0x99：凭 length 跳过（前向兼容核心规则）
        let buf = [7u8, 0x99, 0x02, 0xAB, 0xCD, 3, WireType::U8.id(), 9];
        let mut r = TlvReader::new(&buf, &lim());
        let (tag, wire) = r.next_field().unwrap().unwrap();
        assert_eq!((tag, wire), (7, 0x99));
        r.skip().unwrap();
        let (tag, _) = r.next_field().unwrap().unwrap();
        assert_eq!(tag, 3);
        assert_eq!(r.read_u8().unwrap(), 9);
        assert_eq!(r.next_field().unwrap(), None);
    }

    #[test]
    fn reserved_type_rejected() {
        for bad in [0x00u8, 0x0F, 0x40, 0x7F] {
            let buf = [1u8, bad];
            let mut r = TlvReader::new(&buf, &lim());
            assert_eq!(r.next_field(), Err(Error::ReservedType(bad)));
        }
    }

    #[test]
    fn auto_skip_unconsumed() {
        let mut buf = Vec::new();
        let mut w = TlvWriter::new(&mut buf);
        w.u64(1, 77);
        w.u8(2, 5);
        let mut r = TlvReader::new(&buf, &lim());
        assert_eq!(r.next_field().unwrap(), Some((1, WireType::U64.id())));
        // 不读值直接 next → 自动跳过
        assert_eq!(r.next_field().unwrap(), Some((2, WireType::U8.id())));
        assert_eq!(r.read_u8().unwrap(), 5);
    }

    #[test]
    fn nested_object_and_array() {
        let mut buf = Vec::new();
        let mut w = TlvWriter::new(&mut buf);
        w.array_objects(38, 2, |i, ww| {
            ww.u16(39, 0x0101 + i as u16);
            ww.u16(40, 1);
            ww.u16(41, 1);
        });
        w.object(42, |ww| {
            ww.bool(43, true);
            ww.utf8(44, "嵌套");
        });

        let mut r = TlvReader::new(&buf, &lim());
        assert_eq!(r.next_field().unwrap().unwrap().0, 38);
        let mut arr = r.read_array().unwrap();
        assert_eq!(arr.elem_wire(), WireType::Object.id());
        let e0 = arr.next_element().unwrap().unwrap();
        let mut r0 = TlvReader::new(e0, &lim());
        assert_eq!(r0.next_field().unwrap().unwrap().0, 39);
        assert_eq!(r0.read_u16().unwrap(), 0x0101);
        let e1 = arr.next_element().unwrap().unwrap();
        let mut r1 = TlvReader::new(e1, &lim());
        r1.next_field().unwrap();
        assert_eq!(r1.read_u16().unwrap(), 0x0102);
        assert!(arr.next_element().unwrap().is_none());

        assert_eq!(r.next_field().unwrap().unwrap().0, 42);
        let mut obj = r.read_object().unwrap();
        obj.next_field().unwrap();
        assert!(obj.read_bool().unwrap());
        obj.next_field().unwrap();
        assert_eq!(obj.read_utf8().unwrap(), "嵌套");
        assert_eq!(r.next_field().unwrap(), None);
    }

    #[test]
    fn depth_limit() {
        // 逐层包裹 20 层 OBJECT → 超过默认深度 16
        let mut nest: Vec<u8> = {
            let mut v = Vec::new();
            TlvWriter::new(&mut v).u8(1, 1);
            v
        };
        for _ in 0..20 {
            let mut outer = Vec::new();
            {
                let mut w = TlvWriter::new(&mut outer);
                w.object(1, |ww| ww.out.extend_from_slice(&nest));
            }
            nest = outer;
        }
        let mut r = TlvReader::new(&nest, &lim());
        let mut hit = false;
        loop {
            match r.next_field() {
                Ok(Some(_)) => match r.read_object() {
                    Ok(sub) => r = sub,
                    Err(Error::DepthLimitExceeded(_)) => {
                        hit = true;
                        break;
                    }
                    Err(e) => panic!("unexpected: {e}"),
                },
                Ok(None) => break,
                Err(e) => panic!("unexpected: {e}"),
            }
        }
        assert!(hit, "应触发深度限制");
    }

    #[test]
    fn bool_strict() {
        let buf = [1u8, WireType::Bool.id(), 2];
        let mut r = TlvReader::new(&buf, &lim());
        r.next_field().unwrap();
        assert_eq!(r.read_bool(), Err(Error::NonCanonicalBool(2)));
    }

    #[test]
    fn wire_type_mismatch() {
        let mut buf = Vec::new();
        let mut w = TlvWriter::new(&mut buf);
        w.u8(1, 1);
        let mut r = TlvReader::new(&buf, &lim());
        r.next_field().unwrap();
        assert_eq!(
            r.read_u16(),
            Err(Error::UnexpectedWireType {
                expected: WireType::U16.id(),
                actual: WireType::U8.id()
            })
        );
    }
}
