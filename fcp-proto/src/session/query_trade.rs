//! 当日成交查询（0x56）——M4a 查询消息。

const T_CL_ORD_ID: u64 = tags::CL_ORD_ID as u64;
const T_EXEC_ID: u64 = tags::EXEC_ID as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x56;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[2, 17];

/// 当日成交查询（TLV 模式，借用解码）。
#[derive(Clone, Debug, PartialEq)]
pub struct QueryTrade {
    pub cl_ord_id: u64,
    pub exec_id: u64,
}

impl TlvEncode for QueryTrade {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u64(T_CL_ORD_ID, self.cl_ord_id);
        w.u64(T_EXEC_ID, self.exec_id);
    }
}

impl<'a> TlvDecode<'a> for QueryTrade {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut cl_ord_id: Option<u64> = None;
        let mut exec_id: Option<u64> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_CL_ORD_ID if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    cl_ord_id = Some(r.read_u64()?);
                }
                T_EXEC_ID if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    exec_id = Some(r.read_u64()?);
                }
                // 已见过的已知 tag → 重复，拒绝
                T_CL_ORD_ID | T_EXEC_ID => return Err(Error::DuplicateTag(tag)),
                _ => r.skip()?,
            }
        }
        Ok(Self {
            cl_ord_id: cl_ord_id.ok_or(Error::MissingRequiredField(T_CL_ORD_ID))?,
            exec_id: exec_id.ok_or(Error::MissingRequiredField(T_EXEC_ID))?,
        })
    }
}
