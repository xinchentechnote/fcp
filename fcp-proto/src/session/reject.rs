//! 会话级拒绝（0x4C）——文档 §9.8。

const T_REF_SEQ_NUM: u64 = tags::REF_SEQ_NUM as u64;
const T_REF_MSG_TYPE: u64 = tags::REF_MSG_TYPE as u64;
const T_SESSION_REJECT_REASON: u64 = tags::SESSION_REJECT_REASON as u64;
const T_TEXT: u64 = tags::TEXT as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use crate::types::*;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x4C;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[31, 32, 33, 24];

/// 会话级拒绝（TLV 模式；借用解码：字符串/数组引用底层缓冲）。
#[derive(Clone, Debug, PartialEq)]
pub struct Reject<'a> {
    pub ref_seq_num: u64,
    pub ref_msg_type: u16,
    pub session_reject_reason: SessionRejectReason,
    pub text: Option<&'a str>,
}

impl<'a> TlvEncode for Reject<'a> {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u64(T_REF_SEQ_NUM, self.ref_seq_num);
        w.u16(T_REF_MSG_TYPE, self.ref_msg_type);
        w.u16(T_SESSION_REJECT_REASON, self.session_reject_reason.0);
        if let Some(v) = self.text {
            w.utf8(T_TEXT, v);
        }
    }
}

impl<'a> TlvDecode<'a> for Reject<'a> {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut ref_seq_num: Option<u64> = None;
        let mut ref_msg_type: Option<u16> = None;
        let mut session_reject_reason: Option<SessionRejectReason> = None;
        let mut text: Option<&'a str> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_REF_SEQ_NUM if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    ref_seq_num = Some(r.read_u64()?);
                }
                T_REF_MSG_TYPE if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    ref_msg_type = Some(r.read_u16()?);
                }
                T_SESSION_REJECT_REASON if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    session_reject_reason = Some(SessionRejectReason::new(r.read_u16()?));
                }
                T_TEXT if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    text = Some(r.read_utf8()?);
                }
                // 已见过的已知 tag → 重复，拒绝（§8）
                T_REF_SEQ_NUM | T_REF_MSG_TYPE | T_SESSION_REJECT_REASON | T_TEXT => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        Ok(Self {
            ref_seq_num: ref_seq_num.ok_or(Error::MissingRequiredField(T_REF_SEQ_NUM))?,
            ref_msg_type: ref_msg_type.ok_or(Error::MissingRequiredField(T_REF_MSG_TYPE))?,
            session_reject_reason: session_reject_reason
                .ok_or(Error::MissingRequiredField(T_SESSION_REJECT_REASON))?,
            text,
        })
    }
}
