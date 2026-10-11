//! 回报补发请求（0x4A）——文档 §9.6。

const T_FROM_SEQ_NUM: u64 = tags::FROM_SEQ_NUM as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x4A;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[35];

/// 回报补发请求（TLV 模式；借用解码：字符串/数组引用底层缓冲）。
#[derive(Clone, Debug, PartialEq)]
pub struct ReportSync {
    pub from_seq_num: u64,
}

impl TlvEncode for ReportSync {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u64(T_FROM_SEQ_NUM, self.from_seq_num);
    }
}

impl<'a> TlvDecode<'a> for ReportSync {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut from_seq_num: Option<u64> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_FROM_SEQ_NUM if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    from_seq_num = Some(r.read_u64()?);
                }
                // 已见过的已知 tag → 重复，拒绝（§8）
                T_FROM_SEQ_NUM => return Err(Error::DuplicateTag(tag)),
                _ => r.skip()?,
            }
        }
        Ok(ReportSync {
            from_seq_num: from_seq_num.ok_or(Error::MissingRequiredField(T_FROM_SEQ_NUM))?,
        })
    }
}
