//! 成交回报（0x44）——fbdl packet Trade / 文档 §5.5。

use crate::codec::{FastPathDecode, FastPathEncode, TlvDecode, TlvEncode};
use crate::field_spec::FieldSpec;
use crate::tags;
use crate::types::*;
use flexbin::fastpath::{FpReader, FpWriter};
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::wire::WireType;
use flexbin::{Decimal, Error, Result, Timestamp};

pub const MSG_TYPE: u16 = 0x44;
pub const SCHEMA_ID: u16 = 0x105;
pub const SCHEMA_VERSION: u16 = 1;
pub const BLOCK_LENGTH: u16 = 80;

/// 布局元数据（SchemaDefines 下发与 xtask 对拍数据源，golden bytes 锁定）。
pub const FIELD_SPECS: &[FieldSpec] = &[
    FieldSpec::req(tags::SEQ_NUM, WireType::U64, 0, 8),
    FieldSpec::req(tags::TRANSACT_TIME, WireType::Timestamp, 8, 8),
    FieldSpec::req(tags::CL_ORD_ID, WireType::U64, 16, 8),
    FieldSpec::req(tags::EXEC_ID, WireType::U64, 24, 8),
    FieldSpec::req(tags::LAST_QTY, WireType::I64, 32, 8),
    FieldSpec::req(tags::CUM_QTY, WireType::I64, 40, 8),
    FieldSpec::req(tags::LEAVES_QTY, WireType::I64, 48, 8),
    FieldSpec::req(tags::LAST_PX, WireType::Decimal, 56, 9),
    FieldSpec::pad(65, 3),
    FieldSpec::req(tags::SECURITY_ID, WireType::U32, 68, 4),
    FieldSpec::req(tags::MARKET, WireType::U8, 72, 1),
    FieldSpec::req(tags::SIDE, WireType::U8, 73, 1),
    FieldSpec::req(tags::ORD_STATUS, WireType::U8, 74, 1),
    FieldSpec::pad(75, 5),
];

/// 成交回报（全定长字段，`Copy`，解码零分配）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trade {
    pub seq_num: u64,
    pub transact_time: Timestamp,
    pub cl_ord_id: ClOrdID,
    pub exec_id: ExecID,
    pub last_qty: i64,
    pub cum_qty: i64,
    pub leaves_qty: i64,
    pub last_px: Decimal,
    pub security_id: SecurityID,
    pub market: Market,
    pub side: Side,
    pub ord_status: OrdStatus,
}

impl Default for Trade {
    fn default() -> Self {
        Trade {
            seq_num: 0,
            transact_time: Timestamp::from_nanos(0),
            cl_ord_id: ClOrdID::new(0),
            exec_id: ExecID::new(0),
            last_qty: 0,
            cum_qty: 0,
            leaves_qty: 0,
            last_px: Decimal::ZERO,
            security_id: SecurityID::new(0),
            market: Market::Sse,
            side: Side::Buy,
            ord_status: OrdStatus::New,
        }
    }
}

impl FastPathEncode for Trade {
    const MSG_TYPE: u16 = MSG_TYPE;
    const SCHEMA_ID: u16 = SCHEMA_ID;
    const SCHEMA_VERSION: u16 = SCHEMA_VERSION;
    const BLOCK_LENGTH: u16 = BLOCK_LENGTH;

    #[inline]
    fn encode_fp(&self, w: &mut FpWriter<'_>) {
        w.u64(self.seq_num);
        w.timestamp(self.transact_time);
        w.u64(self.cl_ord_id.get());
        w.u64(self.exec_id.get());
        w.i64(self.last_qty);
        w.i64(self.cum_qty);
        w.i64(self.leaves_qty);
        w.decimal(&self.last_px);
        w.pad(3);
        w.u32(self.security_id.get());
        w.u8(self.market.raw());
        w.u8(self.side.raw());
        w.u8(self.ord_status.raw());
        w.pad(5);
    }
}

impl FastPathDecode for Trade {
    #[inline]
    fn decode_fp(r: &mut FpReader<'_>) -> Result<Self> {
        let seq_num = r.u64()?;
        let transact_time = r.timestamp()?;
        let cl_ord_id = ClOrdID::new(r.u64()?);
        let exec_id = ExecID::new(r.u64()?);
        let last_qty = r.i64()?;
        let cum_qty = r.i64()?;
        let leaves_qty = r.i64()?;
        let last_px = r.decimal()?;
        r.pad(3)?;
        let security_id = SecurityID::new(r.u32()?);
        let market = Market::from_raw(r.u8()?);
        let side = Side::from_raw(r.u8()?);
        let ord_status = OrdStatus::from_raw(r.u8()?);
        r.pad(5)?;
        Ok(Trade {
            seq_num,
            transact_time,
            cl_ord_id,
            exec_id,
            last_qty,
            cum_qty,
            leaves_qty,
            last_px,
            security_id,
            market,
            side,
            ord_status,
        })
    }
}

// TLV 模式（协商降级 EncodeMode=2）

const T_SEQ_NUM: u64 = tags::SEQ_NUM as u64;
const T_TRANSACT_TIME: u64 = tags::TRANSACT_TIME as u64;
const T_CL_ORD_ID: u64 = tags::CL_ORD_ID as u64;
const T_EXEC_ID: u64 = tags::EXEC_ID as u64;
const T_LAST_QTY: u64 = tags::LAST_QTY as u64;
const T_CUM_QTY: u64 = tags::CUM_QTY as u64;
const T_LEAVES_QTY: u64 = tags::LEAVES_QTY as u64;
const T_LAST_PX: u64 = tags::LAST_PX as u64;
const T_SECURITY_ID: u64 = tags::SECURITY_ID as u64;
const T_MARKET: u64 = tags::MARKET as u64;
const T_SIDE: u64 = tags::SIDE as u64;
const T_ORD_STATUS: u64 = tags::ORD_STATUS as u64;

/// TLV 必填字段位表（bit 位与 seen 掩码一致）。
const REQ_BITS: &[(u32, u64)] = &[
    (0, T_SEQ_NUM),
    (1, T_TRANSACT_TIME),
    (2, T_CL_ORD_ID),
    (3, T_EXEC_ID),
    (4, T_LAST_QTY),
    (5, T_CUM_QTY),
    (6, T_LEAVES_QTY),
    (7, T_LAST_PX),
    (8, T_SECURITY_ID),
    (9, T_MARKET),
    (10, T_SIDE),
    (11, T_ORD_STATUS),
];

impl TlvEncode for Trade {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u64(T_SEQ_NUM, self.seq_num);
        w.timestamp(T_TRANSACT_TIME, self.transact_time);
        w.u64(T_CL_ORD_ID, self.cl_ord_id.get());
        w.u64(T_EXEC_ID, self.exec_id.get());
        w.i64(T_LAST_QTY, self.last_qty);
        w.i64(T_CUM_QTY, self.cum_qty);
        w.i64(T_LEAVES_QTY, self.leaves_qty);
        w.decimal(T_LAST_PX, &self.last_px);
        w.u32(T_SECURITY_ID, self.security_id.get());
        w.u8(T_MARKET, self.market.raw());
        w.u8(T_SIDE, self.side.raw());
        w.u8(T_ORD_STATUS, self.ord_status.raw());
    }
}

impl<'a> TlvDecode<'a> for Trade {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut m = Trade::default();
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_SEQ_NUM if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    m.seq_num = r.read_u64()?;
                }
                T_TRANSACT_TIME if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    m.transact_time = r.read_timestamp()?;
                }
                T_CL_ORD_ID if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    m.cl_ord_id = ClOrdID::new(r.read_u64()?);
                }
                T_EXEC_ID if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    m.exec_id = ExecID::new(r.read_u64()?);
                }
                T_LAST_QTY if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    m.last_qty = r.read_i64()?;
                }
                T_CUM_QTY if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    m.cum_qty = r.read_i64()?;
                }
                T_LEAVES_QTY if seen & (1 << 6) == 0 => {
                    seen |= 1 << 6;
                    m.leaves_qty = r.read_i64()?;
                }
                T_LAST_PX if seen & (1 << 7) == 0 => {
                    seen |= 1 << 7;
                    m.last_px = r.read_decimal()?;
                }
                T_SECURITY_ID if seen & (1 << 8) == 0 => {
                    seen |= 1 << 8;
                    m.security_id = SecurityID::new(r.read_u32()?);
                }
                T_MARKET if seen & (1 << 9) == 0 => {
                    seen |= 1 << 9;
                    m.market = Market::from_raw(r.read_u8()?);
                }
                T_SIDE if seen & (1 << 10) == 0 => {
                    seen |= 1 << 10;
                    m.side = Side::from_raw(r.read_u8()?);
                }
                T_ORD_STATUS if seen & (1 << 11) == 0 => {
                    seen |= 1 << 11;
                    m.ord_status = OrdStatus::from_raw(r.read_u8()?);
                }
                // 已见过的本消息已知 tag → 重复，拒绝（§8）
                T_SEQ_NUM | T_TRANSACT_TIME | T_CL_ORD_ID | T_EXEC_ID | T_LAST_QTY | T_CUM_QTY
                | T_LEAVES_QTY | T_LAST_PX | T_SECURITY_ID | T_MARKET | T_SIDE | T_ORD_STATUS => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        for (bit, t) in REQ_BITS {
            if seen & (1 << bit) == 0 {
                return Err(Error::MissingRequiredField(*t));
            }
        }
        Ok(m)
    }
}
