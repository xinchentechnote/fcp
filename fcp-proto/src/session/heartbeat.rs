//! 心跳（0x49）——文档 §9.5。

const T_LAST_RECV_SEQ_NUM: u64 = tags::LAST_RECV_SEQ_NUM as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x49;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[37];

/// 心跳（TLV 模式；借用解码：字符串/数组引用底层缓冲）。
#[derive(Clone, Debug, PartialEq)]
pub struct Heartbeat {
    pub last_recv_seq_num: u64,
}

impl TlvEncode for Heartbeat {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u64(T_LAST_RECV_SEQ_NUM, self.last_recv_seq_num);
    }
}

impl<'a> TlvDecode<'a> for Heartbeat {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut last_recv_seq_num: Option<u64> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_LAST_RECV_SEQ_NUM if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    last_recv_seq_num = Some(r.read_u64()?);
                }
                // 已见过的已知 tag → 重复，拒绝（§8）
                T_LAST_RECV_SEQ_NUM => return Err(Error::DuplicateTag(tag)),
                _ => r.skip()?,
            }
        }
        Ok(Heartbeat {
            last_recv_seq_num: last_recv_seq_num
                .ok_or(Error::MissingRequiredField(T_LAST_RECV_SEQ_NUM))?,
        })
    }
}
