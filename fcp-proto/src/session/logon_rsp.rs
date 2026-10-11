//! 登录应答（0x47）——文档 §9.3。

const T_SESSION_STATUS: u64 = tags::SESSION_STATUS as u64;
const T_TRADE_DATE: u64 = tags::TRADE_DATE as u64;
const T_HEART_BT_INT: u64 = tags::HEART_BT_INT as u64;
const T_ACCOUNT_BINDINGS: u64 = tags::ACCOUNT_BINDINGS as u64;
const T_TEXT: u64 = tags::TEXT as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::session::objects::*;
use crate::tags;
use crate::types::*;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x47;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[22, 28, 23, 29, 24];

/// 登录应答（TLV 模式；借用解码：字符串/数组引用底层缓冲）。
#[derive(Clone, Debug, PartialEq)]
pub struct LogonRsp<'a> {
    pub session_status: SessionStatus,
    pub trade_date: u32,
    pub heart_bt_int: u16,
    pub account_bindings: Vec<AccountBinding<'a>>,
    pub text: Option<&'a str>,
}

impl<'a> TlvEncode for LogonRsp<'a> {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u16(T_SESSION_STATUS, self.session_status.0);
        w.u32(T_TRADE_DATE, self.trade_date);
        w.u16(T_HEART_BT_INT, self.heart_bt_int);
        w.array_objects(T_ACCOUNT_BINDINGS, self.account_bindings.len(), |i, ww| {
            self.account_bindings[i].encode_tlv(ww)
        });
        if let Some(v) = self.text {
            w.utf8(T_TEXT, v);
        }
    }
}

impl<'a> TlvDecode<'a> for LogonRsp<'a> {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut session_status: Option<SessionStatus> = None;
        let mut trade_date: Option<u32> = None;
        let mut heart_bt_int: Option<u16> = None;
        let mut account_bindings: Option<Vec<AccountBinding<'a>>> = None;
        let mut text: Option<&'a str> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_SESSION_STATUS if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    session_status = Some(SessionStatus::new(r.read_u16()?));
                }
                T_TRADE_DATE if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    trade_date = Some(r.read_u32()?);
                }
                T_HEART_BT_INT if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    heart_bt_int = Some(r.read_u16()?);
                }
                T_ACCOUNT_BINDINGS if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    let lim = r.limits();
                    let mut arr = r.read_array()?;
                    let mut v = Vec::with_capacity(arr.remaining() as usize);
                    while let Some(elem) = arr.next_element()? {
                        v.push(<AccountBinding<'a> as TlvDecode<'a>>::decode_tlv(
                            &mut TlvReader::new(elem, &lim),
                        )?);
                    }
                    account_bindings = Some(v);
                }
                T_TEXT if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    text = Some(r.read_utf8()?);
                }
                // 已见过的已知 tag → 重复，拒绝（§8）
                T_SESSION_STATUS | T_TRADE_DATE | T_HEART_BT_INT | T_ACCOUNT_BINDINGS | T_TEXT => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        Ok(Self {
            session_status: session_status.ok_or(Error::MissingRequiredField(T_SESSION_STATUS))?,
            trade_date: trade_date.ok_or(Error::MissingRequiredField(T_TRADE_DATE))?,
            heart_bt_int: heart_bt_int.ok_or(Error::MissingRequiredField(T_HEART_BT_INT))?,
            account_bindings: account_bindings
                .ok_or(Error::MissingRequiredField(T_ACCOUNT_BINDINGS))?,
            text,
        })
    }
}
