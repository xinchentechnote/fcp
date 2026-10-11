//! 资金查询应答（0x51）——M4a 查询消息。

const T_SESSION_STATUS: u64 = tags::SESSION_STATUS as u64;
const T_ACCOUNT_ID: u64 = tags::ACCOUNT_ID as u64;
const T_MARKET: u64 = tags::MARKET as u64;
const T_AVAILABLE: u64 = tags::AVAILABLE as u64;
const T_FROZEN: u64 = tags::FROZEN as u64;
const T_TOTAL_EQUITY: u64 = tags::TOTAL_EQUITY as u64;
const T_CURRENCY: u64 = tags::CURRENCY as u64;
const T_IS_LAST: u64 = tags::IS_LAST as u64;
const T_TEXT: u64 = tags::TEXT as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use crate::types::*;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Decimal, Error, Result};

pub const MSG_TYPE: u16 = 0x51;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[22, 9, 5, 60, 61, 62, 63, 64, 24];

/// 资金查询应答（TLV 模式，借用解码）。
#[derive(Clone, Debug, PartialEq)]
pub struct QueryAccountRsp<'a> {
    pub session_status: u16,
    pub account_id: u32,
    pub market: Market,
    pub available: Decimal,
    pub frozen: Decimal,
    pub total_equity: Decimal,
    pub currency: Option<&'a str>,
    pub is_last: bool,
    pub text: Option<&'a str>,
}

impl<'a> TlvEncode for QueryAccountRsp<'a> {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u16(T_SESSION_STATUS, self.session_status);
        w.u32(T_ACCOUNT_ID, self.account_id);
        w.u8(T_MARKET, self.market.raw());
        w.decimal(T_AVAILABLE, &self.available);
        w.decimal(T_FROZEN, &self.frozen);
        w.decimal(T_TOTAL_EQUITY, &self.total_equity);
        if let Some(v) = self.currency {
            w.utf8(T_CURRENCY, v);
        }
        w.bool(T_IS_LAST, self.is_last);
        if let Some(v) = self.text {
            w.utf8(T_TEXT, v);
        }
    }
}

impl<'a> TlvDecode<'a> for QueryAccountRsp<'a> {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut session_status: Option<u16> = None;
        let mut account_id: Option<u32> = None;
        let mut market: Option<Market> = None;
        let mut available: Option<Decimal> = None;
        let mut frozen: Option<Decimal> = None;
        let mut total_equity: Option<Decimal> = None;
        let mut currency: Option<&'a str> = None;
        let mut is_last: Option<bool> = None;
        let mut text: Option<&'a str> = None;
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
                T_MARKET if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    market = Some(Market::from_raw(r.read_u8()?));
                }
                T_AVAILABLE if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    available = Some(r.read_decimal()?);
                }
                T_FROZEN if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    frozen = Some(r.read_decimal()?);
                }
                T_TOTAL_EQUITY if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    total_equity = Some(r.read_decimal()?);
                }
                T_CURRENCY if seen & (1 << 6) == 0 => {
                    seen |= 1 << 6;
                    currency = Some(r.read_utf8()?);
                }
                T_IS_LAST if seen & (1 << 7) == 0 => {
                    seen |= 1 << 7;
                    is_last = Some(r.read_bool()?);
                }
                T_TEXT if seen & (1 << 8) == 0 => {
                    seen |= 1 << 8;
                    text = Some(r.read_utf8()?);
                }
                // 已见过的已知 tag → 重复，拒绝
                T_SESSION_STATUS | T_ACCOUNT_ID | T_MARKET | T_AVAILABLE | T_FROZEN
                | T_TOTAL_EQUITY | T_CURRENCY | T_IS_LAST | T_TEXT => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        Ok(Self {
            session_status: session_status.ok_or(Error::MissingRequiredField(T_SESSION_STATUS))?,
            account_id: account_id.ok_or(Error::MissingRequiredField(T_ACCOUNT_ID))?,
            market: market.ok_or(Error::MissingRequiredField(T_MARKET))?,
            available: available.ok_or(Error::MissingRequiredField(T_AVAILABLE))?,
            frozen: frozen.ok_or(Error::MissingRequiredField(T_FROZEN))?,
            total_equity: total_equity.ok_or(Error::MissingRequiredField(T_TOTAL_EQUITY))?,
            currency,
            is_last: is_last.ok_or(Error::MissingRequiredField(T_IS_LAST))?,
            text,
        })
    }
}
