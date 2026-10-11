//! 注销（0x48）——文档 §9.4。

const T_SESSION_STATUS: u64 = tags::SESSION_STATUS as u64;
const T_TEXT: u64 = tags::TEXT as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use crate::types::*;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x48;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[22, 24];

/// 注销（TLV 模式；借用解码：字符串/数组引用底层缓冲）。
#[derive(Clone, Debug, PartialEq)]
pub struct Logout<'a> {
    pub session_status: SessionStatus,
    pub text: Option<&'a str>,
}

impl<'a> TlvEncode for Logout<'a> {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u16(T_SESSION_STATUS, self.session_status.0);
        if let Some(v) = self.text {
            w.utf8(T_TEXT, v);
        }
    }
}

impl<'a> TlvDecode<'a> for Logout<'a> {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut session_status: Option<SessionStatus> = None;
        let mut text: Option<&'a str> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_SESSION_STATUS if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    session_status = Some(SessionStatus::new(r.read_u16()?));
                }
                T_TEXT if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    text = Some(r.read_utf8()?);
                }
                // 已见过的已知 tag → 重复，拒绝（§8）
                T_SESSION_STATUS | T_TEXT => return Err(Error::DuplicateTag(tag)),
                _ => r.skip()?,
            }
        }
        Ok(Self {
            session_status: session_status.ok_or(Error::MissingRequiredField(T_SESSION_STATUS))?,
            text,
        })
    }
}
