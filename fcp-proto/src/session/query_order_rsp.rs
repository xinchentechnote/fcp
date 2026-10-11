//! 委托查询应答（0x55）——M4a 查询消息。

const T_SESSION_STATUS: u64 = tags::SESSION_STATUS as u64;
const T_CL_ORD_ID: u64 = tags::CL_ORD_ID as u64;
const T_SECURITY_ID: u64 = tags::SECURITY_ID as u64;
const T_MARKET: u64 = tags::MARKET as u64;
const T_SIDE: u64 = tags::SIDE as u64;
const T_ORD_STATUS: u64 = tags::ORD_STATUS as u64;
const T_PRICE: u64 = tags::PRICE as u64;
const T_ORDER_QTY: u64 = tags::ORDER_QTY as u64;
const T_CUM_QTY: u64 = tags::CUM_QTY as u64;
const T_LEAVES_QTY: u64 = tags::LEAVES_QTY as u64;
const T_TRANSACT_TIME: u64 = tags::TRANSACT_TIME as u64;
const T_IS_LAST: u64 = tags::IS_LAST as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use crate::types::*;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Decimal, Error, Result, Timestamp};

pub const MSG_TYPE: u16 = 0x55;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[22, 2, 4, 5, 6, 14, 10, 11, 20, 21, 12, 64];

/// 委托查询应答（TLV 模式，借用解码）。
#[derive(Clone, Debug, PartialEq)]
pub struct QueryOrderRsp {
    pub session_status: u16,
    pub cl_ord_id: u64,
    pub security_id: u32,
    pub market: Market,
    pub side: Side,
    pub ord_status: OrdStatus,
    pub price: Decimal,
    pub order_qty: i64,
    pub cum_qty: i64,
    pub leaves_qty: i64,
    pub transact_time: Timestamp,
    pub is_last: bool,
}

impl TlvEncode for QueryOrderRsp {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u16(T_SESSION_STATUS, self.session_status);
        w.u64(T_CL_ORD_ID, self.cl_ord_id);
        w.u32(T_SECURITY_ID, self.security_id);
        w.u8(T_MARKET, self.market.raw());
        w.u8(T_SIDE, self.side.raw());
        w.u8(T_ORD_STATUS, self.ord_status.raw());
        w.decimal(T_PRICE, &self.price);
        w.i64(T_ORDER_QTY, self.order_qty);
        w.i64(T_CUM_QTY, self.cum_qty);
        w.i64(T_LEAVES_QTY, self.leaves_qty);
        w.timestamp(T_TRANSACT_TIME, self.transact_time);
        w.bool(T_IS_LAST, self.is_last);
    }
}

impl<'a> TlvDecode<'a> for QueryOrderRsp {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut session_status: Option<u16> = None;
        let mut cl_ord_id: Option<u64> = None;
        let mut security_id: Option<u32> = None;
        let mut market: Option<Market> = None;
        let mut side: Option<Side> = None;
        let mut ord_status: Option<OrdStatus> = None;
        let mut price: Option<Decimal> = None;
        let mut order_qty: Option<i64> = None;
        let mut cum_qty: Option<i64> = None;
        let mut leaves_qty: Option<i64> = None;
        let mut transact_time: Option<Timestamp> = None;
        let mut is_last: Option<bool> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_SESSION_STATUS if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    session_status = Some(r.read_u16()?);
                }
                T_CL_ORD_ID if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    cl_ord_id = Some(r.read_u64()?);
                }
                T_SECURITY_ID if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    security_id = Some(r.read_u32()?);
                }
                T_MARKET if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    market = Some(Market::from_raw(r.read_u8()?));
                }
                T_SIDE if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    side = Some(Side::from_raw(r.read_u8()?));
                }
                T_ORD_STATUS if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    ord_status = Some(OrdStatus::from_raw(r.read_u8()?));
                }
                T_PRICE if seen & (1 << 6) == 0 => {
                    seen |= 1 << 6;
                    price = Some(r.read_decimal()?);
                }
                T_ORDER_QTY if seen & (1 << 7) == 0 => {
                    seen |= 1 << 7;
                    order_qty = Some(r.read_i64()?);
                }
                T_CUM_QTY if seen & (1 << 8) == 0 => {
                    seen |= 1 << 8;
                    cum_qty = Some(r.read_i64()?);
                }
                T_LEAVES_QTY if seen & (1 << 9) == 0 => {
                    seen |= 1 << 9;
                    leaves_qty = Some(r.read_i64()?);
                }
                T_TRANSACT_TIME if seen & (1 << 10) == 0 => {
                    seen |= 1 << 10;
                    transact_time = Some(r.read_timestamp()?);
                }
                T_IS_LAST if seen & (1 << 11) == 0 => {
                    seen |= 1 << 11;
                    is_last = Some(r.read_bool()?);
                }
                // 已见过的已知 tag → 重复，拒绝
                T_SESSION_STATUS | T_CL_ORD_ID | T_SECURITY_ID | T_MARKET | T_SIDE
                | T_ORD_STATUS | T_PRICE | T_ORDER_QTY | T_CUM_QTY | T_LEAVES_QTY
                | T_TRANSACT_TIME | T_IS_LAST => return Err(Error::DuplicateTag(tag)),
                _ => r.skip()?,
            }
        }
        Ok(Self {
            session_status: session_status.ok_or(Error::MissingRequiredField(T_SESSION_STATUS))?,
            cl_ord_id: cl_ord_id.ok_or(Error::MissingRequiredField(T_CL_ORD_ID))?,
            security_id: security_id.ok_or(Error::MissingRequiredField(T_SECURITY_ID))?,
            market: market.ok_or(Error::MissingRequiredField(T_MARKET))?,
            side: side.ok_or(Error::MissingRequiredField(T_SIDE))?,
            ord_status: ord_status.ok_or(Error::MissingRequiredField(T_ORD_STATUS))?,
            price: price.ok_or(Error::MissingRequiredField(T_PRICE))?,
            order_qty: order_qty.ok_or(Error::MissingRequiredField(T_ORDER_QTY))?,
            cum_qty: cum_qty.ok_or(Error::MissingRequiredField(T_CUM_QTY))?,
            leaves_qty: leaves_qty.ok_or(Error::MissingRequiredField(T_LEAVES_QTY))?,
            transact_time: transact_time.ok_or(Error::MissingRequiredField(T_TRANSACT_TIME))?,
            is_last: is_last.ok_or(Error::MissingRequiredField(T_IS_LAST))?,
        })
    }
}
