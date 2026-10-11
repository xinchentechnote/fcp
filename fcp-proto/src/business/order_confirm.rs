//! 确认（委托确认/撤单确认/委托拒绝）（0x42）——fbdl packet OrderConfirm / 文档 §5.3。

use crate::codec::{FastPathDecode, FastPathEncode, TlvDecode, TlvEncode};
use crate::field_spec::FieldSpec;
use crate::tags;
use crate::types::*;
use flexbin::fastpath::{FpReader, FpWriter};
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::wire::WireType;
use flexbin::{Error, Result, Timestamp};

pub const MSG_TYPE: u16 = 0x42;
pub const SCHEMA_ID: u16 = 0x103;
pub const SCHEMA_VERSION: u16 = 1;
pub const BLOCK_LENGTH: u16 = 64;

/// 布局元数据（SchemaDefines 下发与 xtask 对拍数据源，golden bytes 锁定）。
pub const FIELD_SPECS: &[FieldSpec] = &[
    FieldSpec::req(tags::SEQ_NUM, WireType::U64, 0, 8),
    FieldSpec::req(tags::TRANSACT_TIME, WireType::Timestamp, 8, 8),
    FieldSpec::req(tags::CL_ORD_ID, WireType::U64, 16, 8),
    FieldSpec::opt(tags::ORIG_CL_ORD_ID, WireType::U64, 24, 8, 0),
    FieldSpec::req(tags::ORDER_QTY, WireType::I64, 32, 8),
    FieldSpec::req(tags::LEAVES_QTY, WireType::I64, 40, 8),
    FieldSpec::opt(tags::ORD_REJ_REASON, WireType::U16, 48, 2, 1),
    FieldSpec::req(tags::EXEC_TYPE, WireType::U8, 50, 1),
    FieldSpec::req(tags::ORD_STATUS, WireType::U8, 51, 1),
    FieldSpec::req(tags::SECURITY_ID, WireType::U32, 52, 4),
    FieldSpec::req(tags::MARKET, WireType::U8, 56, 1),
    FieldSpec::req(tags::SIDE, WireType::U8, 57, 1),
    FieldSpec::pad(58, 6),
];

/// 确认（委托确认/撤单确认/委托拒绝）（全定长字段，`Copy`，解码零分配）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderConfirm {
    pub seq_num: u64,
    pub transact_time: Timestamp,
    pub cl_ord_id: ClOrdID,
    pub orig_cl_ord_id: Option<ClOrdID>,
    pub order_qty: i64,
    pub leaves_qty: i64,
    pub ord_rej_reason: Option<u16>,
    pub exec_type: ExecType,
    pub ord_status: OrdStatus,
    pub security_id: SecurityID,
    pub market: Market,
    pub side: Side,
}

impl Default for OrderConfirm {
    fn default() -> Self {
        OrderConfirm {
            seq_num: 0,
            transact_time: Timestamp::from_nanos(0),
            cl_ord_id: ClOrdID::new(0),
            orig_cl_ord_id: None,
            order_qty: 0,
            leaves_qty: 0,
            ord_rej_reason: None,
            exec_type: ExecType::OrderConfirm,
            ord_status: OrdStatus::New,
            security_id: SecurityID::new(0),
            market: Market::Sse,
            side: Side::Buy,
        }
    }
}

impl FastPathEncode for OrderConfirm {
    const MSG_TYPE: u16 = MSG_TYPE;
    const SCHEMA_ID: u16 = SCHEMA_ID;
    const SCHEMA_VERSION: u16 = SCHEMA_VERSION;
    const BLOCK_LENGTH: u16 = BLOCK_LENGTH;

    #[inline]
    fn encode_fp(&self, w: &mut FpWriter<'_>) {
        w.u64(self.seq_num);
        w.timestamp(self.transact_time);
        w.u64(self.cl_ord_id.get());
        w.u64_opt(0, self.orig_cl_ord_id.map(|v| v.get()));
        w.i64(self.order_qty);
        w.i64(self.leaves_qty);
        w.u16_opt(1, self.ord_rej_reason);
        w.u8(self.exec_type.raw());
        w.u8(self.ord_status.raw());
        w.u32(self.security_id.get());
        w.u8(self.market.raw());
        w.u8(self.side.raw());
        w.pad(6);
    }
}

impl FastPathDecode for OrderConfirm {
    #[inline]
    fn decode_fp(r: &mut FpReader<'_>) -> Result<Self> {
        let seq_num = r.u64()?;
        let transact_time = r.timestamp()?;
        let cl_ord_id = ClOrdID::new(r.u64()?);
        let orig_cl_ord_id = r.u64_opt(0)?.map(ClOrdID::new);
        let order_qty = r.i64()?;
        let leaves_qty = r.i64()?;
        let ord_rej_reason = r.u16_opt(1)?;
        let exec_type = ExecType::from_raw(r.u8()?);
        let ord_status = OrdStatus::from_raw(r.u8()?);
        let security_id = SecurityID::new(r.u32()?);
        let market = Market::from_raw(r.u8()?);
        let side = Side::from_raw(r.u8()?);
        r.pad(6)?;
        Ok(OrderConfirm {
            seq_num,
            transact_time,
            cl_ord_id,
            orig_cl_ord_id,
            order_qty,
            leaves_qty,
            ord_rej_reason,
            exec_type,
            ord_status,
            security_id,
            market,
            side,
        })
    }
}

// TLV 模式（协商降级 EncodeMode=2）

const T_SEQ_NUM: u64 = tags::SEQ_NUM as u64;
const T_TRANSACT_TIME: u64 = tags::TRANSACT_TIME as u64;
const T_CL_ORD_ID: u64 = tags::CL_ORD_ID as u64;
const T_ORIG_CL_ORD_ID: u64 = tags::ORIG_CL_ORD_ID as u64;
const T_ORDER_QTY: u64 = tags::ORDER_QTY as u64;
const T_LEAVES_QTY: u64 = tags::LEAVES_QTY as u64;
const T_ORD_REJ_REASON: u64 = tags::ORD_REJ_REASON as u64;
const T_EXEC_TYPE: u64 = tags::EXEC_TYPE as u64;
const T_ORD_STATUS: u64 = tags::ORD_STATUS as u64;
const T_SECURITY_ID: u64 = tags::SECURITY_ID as u64;
const T_MARKET: u64 = tags::MARKET as u64;
const T_SIDE: u64 = tags::SIDE as u64;

/// TLV 必填字段位表（bit 位与 seen 掩码一致）。
const REQ_BITS: &[(u32, u64)] = &[
    (0, T_SEQ_NUM),
    (1, T_TRANSACT_TIME),
    (2, T_CL_ORD_ID),
    (4, T_ORDER_QTY),
    (5, T_LEAVES_QTY),
    (7, T_EXEC_TYPE),
    (8, T_ORD_STATUS),
    (9, T_SECURITY_ID),
    (10, T_MARKET),
    (11, T_SIDE),
];

impl TlvEncode for OrderConfirm {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u64(T_SEQ_NUM, self.seq_num);
        w.timestamp(T_TRANSACT_TIME, self.transact_time);
        w.u64(T_CL_ORD_ID, self.cl_ord_id.get());
        if let Some(v) = self.orig_cl_ord_id {
            w.u64(T_ORIG_CL_ORD_ID, v.get());
        }
        w.i64(T_ORDER_QTY, self.order_qty);
        w.i64(T_LEAVES_QTY, self.leaves_qty);
        if let Some(v) = self.ord_rej_reason {
            w.u16(T_ORD_REJ_REASON, v);
        }
        w.u8(T_EXEC_TYPE, self.exec_type.raw());
        w.u8(T_ORD_STATUS, self.ord_status.raw());
        w.u32(T_SECURITY_ID, self.security_id.get());
        w.u8(T_MARKET, self.market.raw());
        w.u8(T_SIDE, self.side.raw());
    }
}

impl<'a> TlvDecode<'a> for OrderConfirm {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut m = OrderConfirm::default();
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
                T_ORIG_CL_ORD_ID if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    m.orig_cl_ord_id = Some(ClOrdID::new(r.read_u64()?));
                }
                T_ORDER_QTY if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    m.order_qty = r.read_i64()?;
                }
                T_LEAVES_QTY if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    m.leaves_qty = r.read_i64()?;
                }
                T_ORD_REJ_REASON if seen & (1 << 6) == 0 => {
                    seen |= 1 << 6;
                    m.ord_rej_reason = Some(r.read_u16()?);
                }
                T_EXEC_TYPE if seen & (1 << 7) == 0 => {
                    seen |= 1 << 7;
                    m.exec_type = ExecType::from_raw(r.read_u8()?);
                }
                T_ORD_STATUS if seen & (1 << 8) == 0 => {
                    seen |= 1 << 8;
                    m.ord_status = OrdStatus::from_raw(r.read_u8()?);
                }
                T_SECURITY_ID if seen & (1 << 9) == 0 => {
                    seen |= 1 << 9;
                    m.security_id = SecurityID::new(r.read_u32()?);
                }
                T_MARKET if seen & (1 << 10) == 0 => {
                    seen |= 1 << 10;
                    m.market = Market::from_raw(r.read_u8()?);
                }
                T_SIDE if seen & (1 << 11) == 0 => {
                    seen |= 1 << 11;
                    m.side = Side::from_raw(r.read_u8()?);
                }
                // 已见过的本消息已知 tag → 重复，拒绝（§8）
                T_SEQ_NUM | T_TRANSACT_TIME | T_CL_ORD_ID | T_ORIG_CL_ORD_ID | T_ORDER_QTY
                | T_LEAVES_QTY | T_ORD_REJ_REASON | T_EXEC_TYPE | T_ORD_STATUS | T_SECURITY_ID
                | T_MARKET | T_SIDE => return Err(Error::DuplicateTag(tag)),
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
