//! 登录（0x46）——文档 §9.2。

const T_CLIENT_ID: u64 = tags::CLIENT_ID as u64;
const T_TOKEN: u64 = tags::TOKEN as u64;
const T_HEART_BT_INT: u64 = tags::HEART_BT_INT as u64;
const T_CLIENT_VERSION: u64 = tags::CLIENT_VERSION as u64;
const T_LAST_REPORT_SEQ: u64 = tags::LAST_REPORT_SEQ as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x46;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[25, 26, 23, 27, 34];

/// 登录（TLV 模式；借用解码：字符串/数组引用底层缓冲）。
#[derive(Clone, Debug, PartialEq)]
pub struct Logon<'a> {
    pub client_id: &'a str,
    pub token: Option<&'a [u8]>,
    pub heart_bt_int: Option<u16>,
    pub client_version: Option<&'a str>,
    pub last_report_seq: u64,
}

impl<'a> TlvEncode for Logon<'a> {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.utf8(T_CLIENT_ID, self.client_id);
        if let Some(v) = self.token {
            w.bytes(T_TOKEN, v);
        }
        if let Some(v) = self.heart_bt_int {
            w.u16(T_HEART_BT_INT, v);
        }
        if let Some(v) = self.client_version {
            w.utf8(T_CLIENT_VERSION, v);
        }
        w.u64(T_LAST_REPORT_SEQ, self.last_report_seq);
    }
}

impl<'a> TlvDecode<'a> for Logon<'a> {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut client_id: Option<&'a str> = None;
        let mut token: Option<&'a [u8]> = None;
        let mut heart_bt_int: Option<u16> = None;
        let mut client_version: Option<&'a str> = None;
        let mut last_report_seq: Option<u64> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_CLIENT_ID if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    client_id = Some(r.read_utf8()?);
                }
                T_TOKEN if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    token = Some(r.read_bytes()?);
                }
                T_HEART_BT_INT if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    heart_bt_int = Some(r.read_u16()?);
                }
                T_CLIENT_VERSION if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    client_version = Some(r.read_utf8()?);
                }
                T_LAST_REPORT_SEQ if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    last_report_seq = Some(r.read_u64()?);
                }
                // 已见过的已知 tag → 重复，拒绝（§8）
                T_CLIENT_ID | T_TOKEN | T_HEART_BT_INT | T_CLIENT_VERSION | T_LAST_REPORT_SEQ => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        Ok(Self {
            client_id: client_id.ok_or(Error::MissingRequiredField(T_CLIENT_ID))?,
            token,
            heart_bt_int,
            client_version,
            last_report_seq: last_report_seq
                .ok_or(Error::MissingRequiredField(T_LAST_REPORT_SEQ))?,
        })
    }
}
