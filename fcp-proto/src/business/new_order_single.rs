//! 委托申报（0x0040）——fbdl packet NewOrderSingle / 文档 §5.1。

use crate::codec::{FastPathDecode, FastPathEncode, TlvDecode, TlvEncode};
use crate::field_spec::FieldSpec;
use crate::tags;
use crate::types::*;
use flexbin::fastpath::{FpReader, FpWriter};
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::wire::WireType;
use flexbin::{Decimal, Error, Result};

pub const MSG_TYPE: u16 = 0x0040;
pub const SCHEMA_ID: u16 = 0x0101;
pub const SCHEMA_VERSION: u16 = 1;
pub const BLOCK_LENGTH: u16 = 48;

/// 布局元数据（SchemaDefines 下发与 xtask 对拍数据源，golden bytes 锁定）。
pub const FIELD_SPECS: &[FieldSpec] = &[
    FieldSpec::req(tags::SEQ_NUM, WireType::U64, 0, 8),
    FieldSpec::req(tags::CL_ORD_ID, WireType::U64, 8, 8),
    FieldSpec::req(tags::ORDER_QTY, WireType::I64, 16, 8),
    FieldSpec::req(tags::PRICE, WireType::Decimal, 24, 9),
    FieldSpec::pad(33, 3),
    FieldSpec::req(tags::SECURITY_ID, WireType::U32, 36, 4),
    FieldSpec::req(tags::ACCOUNT_ID, WireType::U32, 40, 4),
    FieldSpec::req(tags::MARKET, WireType::U8, 44, 1),
    FieldSpec::req(tags::SIDE, WireType::U8, 45, 1),
    FieldSpec::req(tags::ORD_TYPE, WireType::U8, 46, 1),
    FieldSpec::opt(tags::TIME_IN_FORCE, WireType::U8, 47, 1, 0),
];

/// 委托申报（全定长字段，`Copy`，解码零分配）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewOrderSingle {
    pub seq_num: u64,
    pub cl_ord_id: ClOrdID,
    pub order_qty: i64,
    pub price: Decimal,
    pub security_id: SecurityID,
    /// 必填，0 = 会话主账户
    pub account_id: AccountID,
    pub market: Market,
    pub side: Side,
    pub ord_type: OrdType,
    /// bitmap bit0；缺省 = 当日有效
    pub time_in_force: Option<TimeInForce>,
}

impl Default for NewOrderSingle {
    fn default() -> Self {
        NewOrderSingle {
            seq_num: 0,
            cl_ord_id: ClOrdID::new(0),
            order_qty: 0,
            price: Decimal::ZERO,
            security_id: SecurityID::new(0),
            account_id: AccountID::new(0),
            market: Market::Sse,
            side: Side::Buy,
            ord_type: OrdType::Limit,
            time_in_force: None,
        }
    }
}

impl FastPathEncode for NewOrderSingle {
    const MSG_TYPE: u16 = MSG_TYPE;
    const SCHEMA_ID: u16 = SCHEMA_ID;
    const SCHEMA_VERSION: u16 = SCHEMA_VERSION;
    const BLOCK_LENGTH: u16 = BLOCK_LENGTH;

    #[inline]
    fn encode_fp(&self, w: &mut FpWriter<'_>) {
        w.u64(self.seq_num);
        w.u64(self.cl_ord_id.get());
        w.i64(self.order_qty);
        w.decimal(&self.price);
        w.pad(3);
        w.u32(self.security_id.get());
        w.u32(self.account_id.get());
        w.u8(self.market.raw());
        w.u8(self.side.raw());
        w.u8(self.ord_type.raw());
        w.u8_opt(0, self.time_in_force.map(|v| v.raw()));
    }
}

impl FastPathDecode for NewOrderSingle {
    #[inline]
    fn decode_fp(r: &mut FpReader<'_>) -> Result<Self> {
        let seq_num = r.u64()?;
        let cl_ord_id = ClOrdID::new(r.u64()?);
        let order_qty = r.i64()?;
        let price = r.decimal()?;
        r.pad(3)?;
        let security_id = SecurityID::new(r.u32()?);
        let account_id = AccountID::new(r.u32()?);
        let market = Market::from_raw(r.u8()?);
        let side = Side::from_raw(r.u8()?);
        let ord_type = OrdType::from_raw(r.u8()?);
        let time_in_force = r.u8_opt(0)?.map(TimeInForce::from_raw);
        Ok(NewOrderSingle {
            seq_num,
            cl_ord_id,
            order_qty,
            price,
            security_id,
            account_id,
            market,
            side,
            ord_type,
            time_in_force,
        })
    }
}

// TLV 模式（协商降级 EncodeMode=2 / 会话层兜底）

const T_SEQ_NUM: u64 = tags::SEQ_NUM as u64;
const T_CL_ORD_ID: u64 = tags::CL_ORD_ID as u64;
const T_ORDER_QTY: u64 = tags::ORDER_QTY as u64;
const T_PRICE: u64 = tags::PRICE as u64;
const T_SECURITY_ID: u64 = tags::SECURITY_ID as u64;
const T_ACCOUNT_ID: u64 = tags::ACCOUNT_ID as u64;
const T_MARKET: u64 = tags::MARKET as u64;
const T_SIDE: u64 = tags::SIDE as u64;
const T_ORD_TYPE: u64 = tags::ORD_TYPE as u64;
const T_TIME_IN_FORCE: u64 = tags::TIME_IN_FORCE as u64;

/// TLV 必填字段位表（bit 位与 seen 掩码一致）。
const REQ_BITS: &[(u32, u64)] = &[
    (0, T_SEQ_NUM),
    (1, T_CL_ORD_ID),
    (2, T_ORDER_QTY),
    (3, T_PRICE),
    (4, T_SECURITY_ID),
    (5, T_ACCOUNT_ID),
    (6, T_MARKET),
    (7, T_SIDE),
    (8, T_ORD_TYPE),
];

impl TlvEncode for NewOrderSingle {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u64(T_SEQ_NUM, self.seq_num);
        w.u64(T_CL_ORD_ID, self.cl_ord_id.get());
        w.i64(T_ORDER_QTY, self.order_qty);
        w.decimal(T_PRICE, &self.price);
        w.u32(T_SECURITY_ID, self.security_id.get());
        w.u32(T_ACCOUNT_ID, self.account_id.get());
        w.u8(T_MARKET, self.market.raw());
        w.u8(T_SIDE, self.side.raw());
        w.u8(T_ORD_TYPE, self.ord_type.raw());
        if let Some(v) = self.time_in_force {
            w.u8(T_TIME_IN_FORCE, v.raw());
        }
    }
}

impl<'a> TlvDecode<'a> for NewOrderSingle {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut m = NewOrderSingle::default();
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_SEQ_NUM if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    m.seq_num = r.read_u64()?;
                }
                T_CL_ORD_ID if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    m.cl_ord_id = ClOrdID::new(r.read_u64()?);
                }
                T_ORDER_QTY if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    m.order_qty = r.read_i64()?;
                }
                T_PRICE if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    m.price = r.read_decimal()?;
                }
                T_SECURITY_ID if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    m.security_id = SecurityID::new(r.read_u32()?);
                }
                T_ACCOUNT_ID if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    m.account_id = AccountID::new(r.read_u32()?);
                }
                T_MARKET if seen & (1 << 6) == 0 => {
                    seen |= 1 << 6;
                    m.market = Market::from_raw(r.read_u8()?);
                }
                T_SIDE if seen & (1 << 7) == 0 => {
                    seen |= 1 << 7;
                    m.side = Side::from_raw(r.read_u8()?);
                }
                T_ORD_TYPE if seen & (1 << 8) == 0 => {
                    seen |= 1 << 8;
                    m.ord_type = OrdType::from_raw(r.read_u8()?);
                }
                T_TIME_IN_FORCE if seen & (1 << 9) == 0 => {
                    seen |= 1 << 9;
                    m.time_in_force = Some(TimeInForce::from_raw(r.read_u8()?));
                }
                // 已见过的本消息已知 tag → 重复，拒绝（§8）
                T_SEQ_NUM | T_CL_ORD_ID | T_ORDER_QTY | T_PRICE | T_SECURITY_ID | T_ACCOUNT_ID
                | T_MARKET | T_SIDE | T_ORD_TYPE | T_TIME_IN_FORCE => {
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
