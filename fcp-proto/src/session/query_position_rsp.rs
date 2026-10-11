//! 持仓查询应答（0x53）——M4a 查询消息。

const T_SESSION_STATUS: u64 = tags::SESSION_STATUS as u64;
const T_ACCOUNT_ID: u64 = tags::ACCOUNT_ID as u64;
const T_SECURITY_ID: u64 = tags::SECURITY_ID as u64;
const T_MARKET: u64 = tags::MARKET as u64;
const T_TOTAL_QTY: u64 = tags::TOTAL_QTY as u64;
const T_LEAVES_QTY: u64 = tags::LEAVES_QTY as u64;
const T_FROZEN_QTY: u64 = tags::FROZEN_QTY as u64;
const T_COST_PRICE: u64 = tags::COST_PRICE as u64;
const T_MARKET_PX: u64 = tags::MARKET_PX as u64;
const T_PNL: u64 = tags::PNL as u64;
const T_IS_LAST: u64 = tags::IS_LAST as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use crate::types::*;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Decimal, Error, Result};

pub const MSG_TYPE: u16 = 0x53;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[22, 9, 4, 5, 65, 21, 66, 67, 68, 69, 64];

/// 持仓查询应答（TLV 模式，借用解码）。
#[derive(Clone, Debug, PartialEq)]
pub struct QueryPositionRsp {
    pub session_status: u16,
    pub account_id: u32,
    pub security_id: u32,
    pub market: Market,
    pub total_qty: i64,
    pub leaves_qty: i64,
    pub frozen_qty: i64,
    pub cost_price: Decimal,
    pub market_px: Option<Decimal>,
    pub pnl: Option<Decimal>,
    pub is_last: bool,
}

impl TlvEncode for QueryPositionRsp {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u16(T_SESSION_STATUS, self.session_status);
        w.u32(T_ACCOUNT_ID, self.account_id);
        w.u32(T_SECURITY_ID, self.security_id);
        w.u8(T_MARKET, self.market.raw());
        w.i64(T_TOTAL_QTY, self.total_qty);
        w.i64(T_LEAVES_QTY, self.leaves_qty);
        w.i64(T_FROZEN_QTY, self.frozen_qty);
        w.decimal(T_COST_PRICE, &self.cost_price);
        if let Some(v) = self.market_px {
            w.decimal(T_MARKET_PX, &v);
        }
        if let Some(v) = self.pnl {
            w.decimal(T_PNL, &v);
        }
        w.bool(T_IS_LAST, self.is_last);
    }
}

impl<'a> TlvDecode<'a> for QueryPositionRsp {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut session_status: Option<u16> = None;
        let mut account_id: Option<u32> = None;
        let mut security_id: Option<u32> = None;
        let mut market: Option<Market> = None;
        let mut total_qty: Option<i64> = None;
        let mut leaves_qty: Option<i64> = None;
        let mut frozen_qty: Option<i64> = None;
        let mut cost_price: Option<Decimal> = None;
        let mut market_px: Option<Decimal> = None;
        let mut pnl: Option<Decimal> = None;
        let mut is_last: Option<bool> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_SESSION_STATUS if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    session_status = Some(r.read_u16()?);
                }
                T_ACCOUNT_ID if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    account_id = Some(r.read_u32()?);
                }
                T_SECURITY_ID if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    security_id = Some(r.read_u32()?);
                }
                T_MARKET if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    market = Some(Market::from_raw(r.read_u8()?));
                }
                T_TOTAL_QTY if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    total_qty = Some(r.read_i64()?);
                }
                T_LEAVES_QTY if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    leaves_qty = Some(r.read_i64()?);
                }
                T_FROZEN_QTY if seen & (1 << 6) == 0 => {
                    seen |= 1 << 6;
                    frozen_qty = Some(r.read_i64()?);
                }
                T_COST_PRICE if seen & (1 << 7) == 0 => {
                    seen |= 1 << 7;
                    cost_price = Some(r.read_decimal()?);
                }
                T_MARKET_PX if seen & (1 << 8) == 0 => {
                    seen |= 1 << 8;
                    market_px = Some(r.read_decimal()?);
                }
                T_PNL if seen & (1 << 9) == 0 => {
                    seen |= 1 << 9;
                    pnl = Some(r.read_decimal()?);
                }
                T_IS_LAST if seen & (1 << 10) == 0 => {
                    seen |= 1 << 10;
                    is_last = Some(r.read_bool()?);
                }
                // 已见过的已知 tag → 重复，拒绝
                T_SESSION_STATUS | T_ACCOUNT_ID | T_SECURITY_ID | T_MARKET | T_TOTAL_QTY
                | T_LEAVES_QTY | T_FROZEN_QTY | T_COST_PRICE | T_MARKET_PX | T_PNL | T_IS_LAST => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        Ok(Self {
            session_status: session_status.ok_or(Error::MissingRequiredField(T_SESSION_STATUS))?,
            account_id: account_id.ok_or(Error::MissingRequiredField(T_ACCOUNT_ID))?,
            security_id: security_id.ok_or(Error::MissingRequiredField(T_SECURITY_ID))?,
            market: market.ok_or(Error::MissingRequiredField(T_MARKET))?,
            total_qty: total_qty.ok_or(Error::MissingRequiredField(T_TOTAL_QTY))?,
            leaves_qty: leaves_qty.ok_or(Error::MissingRequiredField(T_LEAVES_QTY))?,
            frozen_qty: frozen_qty.ok_or(Error::MissingRequiredField(T_FROZEN_QTY))?,
            cost_price: cost_price.ok_or(Error::MissingRequiredField(T_COST_PRICE))?,
            market_px,
            pnl,
            is_last: is_last.ok_or(Error::MissingRequiredField(T_IS_LAST))?,
        })
    }
}
