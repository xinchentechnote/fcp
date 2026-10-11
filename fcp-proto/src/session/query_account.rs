//! 资金查询（0x50）——M4a 查询消息。

const T_ACCOUNT_ID: u64 = tags::ACCOUNT_ID as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x50;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[9];

/// 资金查询（TLV 模式，借用解码）。
#[derive(Clone, Debug, PartialEq)]
pub struct QueryAccount {
    pub account_id: u32,
}

impl TlvEncode for QueryAccount {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u32(T_ACCOUNT_ID, self.account_id);
    }
}

impl<'a> TlvDecode<'a> for QueryAccount {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut account_id: Option<u32> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_ACCOUNT_ID if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    account_id = Some(r.read_u32()?);
                }
                // 已见过的已知 tag → 重复，拒绝
                T_ACCOUNT_ID => return Err(Error::DuplicateTag(tag)),
                _ => r.skip()?,
            }
        }
        Ok(Self {
            account_id: account_id.ok_or(Error::MissingRequiredField(T_ACCOUNT_ID))?,
        })
    }
}
