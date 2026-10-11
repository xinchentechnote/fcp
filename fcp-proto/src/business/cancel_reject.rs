//! 撤单失败（0x43）——fbdl packet CancelReject / 文档 §5.4。

use crate::codec::{FastPathDecode, FastPathEncode, TlvDecode, TlvEncode};
use crate::field_spec::FieldSpec;
use crate::tags;
use crate::types::*;
use flexbin::fastpath::{FpReader, FpWriter};
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::wire::WireType;
use flexbin::{Error, Result, Timestamp};

pub const MSG_TYPE: u16 = 0x43;
pub const SCHEMA_ID: u16 = 0x104;
pub const SCHEMA_VERSION: u16 = 1;
pub const BLOCK_LENGTH: u16 = 40;

/// 布局元数据（SchemaDefines 下发与 xtask 对拍数据源，golden bytes 锁定）。
pub const FIELD_SPECS: &[FieldSpec] = &[
    FieldSpec::req(tags::SEQ_NUM, WireType::U64, 0, 8),
    FieldSpec::req(tags::TRANSACT_TIME, WireType::Timestamp, 8, 8),
    FieldSpec::req(tags::CL_ORD_ID, WireType::U64, 16, 8),
    FieldSpec::req(tags::ORIG_CL_ORD_ID, WireType::U64, 24, 8),
    FieldSpec::req(tags::SECURITY_ID, WireType::U32, 32, 4),
    FieldSpec::req(tags::CXL_REJ_REASON, WireType::U16, 36, 2),
    FieldSpec::req(tags::ORD_STATUS, WireType::U8, 38, 1),
    FieldSpec::req(tags::MARKET, WireType::U8, 39, 1),
];

/// 撤单失败（全定长字段，`Copy`，解码零分配）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CancelReject {
    pub seq_num: u64,
    pub transact_time: Timestamp,
    pub cl_ord_id: ClOrdID,
    pub orig_cl_ord_id: ClOrdID,
    pub security_id: SecurityID,
    pub cxl_rej_reason: u16,
    pub ord_status: OrdStatus,
    pub market: Market,
}

impl Default for CancelReject {
    fn default() -> Self {
        CancelReject {
            seq_num: 0,
            transact_time: Timestamp::from_nanos(0),
            cl_ord_id: ClOrdID::new(0),
            orig_cl_ord_id: ClOrdID::new(0),
            security_id: SecurityID::new(0),
            cxl_rej_reason: 0,
            ord_status: OrdStatus::New,
            market: Market::Sse,
        }
    }
}

impl FastPathEncode for CancelReject {
    const MSG_TYPE: u16 = MSG_TYPE;
    const SCHEMA_ID: u16 = SCHEMA_ID;
    const SCHEMA_VERSION: u16 = SCHEMA_VERSION;
    const BLOCK_LENGTH: u16 = BLOCK_LENGTH;

    #[inline]
    fn encode_fp(&self, w: &mut FpWriter<'_>) {
        w.u64(self.seq_num);
        w.timestamp(self.transact_time);
        w.u64(self.cl_ord_id.get());
        w.u64(self.orig_cl_ord_id.get());
        w.u32(self.security_id.get());
        w.u16(self.cxl_rej_reason);
        w.u8(self.ord_status.raw());
        w.u8(self.market.raw());
    }
}

impl FastPathDecode for CancelReject {
    #[inline]
    fn decode_fp(r: &mut FpReader<'_>) -> Result<Self> {
        let seq_num = r.u64()?;
        let transact_time = r.timestamp()?;
        let cl_ord_id = ClOrdID::new(r.u64()?);
        let orig_cl_ord_id = ClOrdID::new(r.u64()?);
        let security_id = SecurityID::new(r.u32()?);
        let cxl_rej_reason = r.u16()?;
        let ord_status = OrdStatus::from_raw(r.u8()?);
        let market = Market::from_raw(r.u8()?);
        Ok(CancelReject {
            seq_num,
            transact_time,
            cl_ord_id,
            orig_cl_ord_id,
            security_id,
            cxl_rej_reason,
            ord_status,
            market,
        })
    }
}

// TLV 模式（协商降级 EncodeMode=2）

const T_SEQ_NUM: u64 = tags::SEQ_NUM as u64;
const T_TRANSACT_TIME: u64 = tags::TRANSACT_TIME as u64;
const T_CL_ORD_ID: u64 = tags::CL_ORD_ID as u64;
const T_ORIG_CL_ORD_ID: u64 = tags::ORIG_CL_ORD_ID as u64;
const T_SECURITY_ID: u64 = tags::SECURITY_ID as u64;
const T_CXL_REJ_REASON: u64 = tags::CXL_REJ_REASON as u64;
const T_ORD_STATUS: u64 = tags::ORD_STATUS as u64;
const T_MARKET: u64 = tags::MARKET as u64;

/// TLV 必填字段位表（bit 位与 seen 掩码一致）。
const REQ_BITS: &[(u32, u64)] = &[
    (0, T_SEQ_NUM),
    (1, T_TRANSACT_TIME),
    (2, T_CL_ORD_ID),
    (3, T_ORIG_CL_ORD_ID),
    (4, T_SECURITY_ID),
    (5, T_CXL_REJ_REASON),
    (6, T_ORD_STATUS),
    (7, T_MARKET),
];

impl TlvEncode for CancelReject {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u64(T_SEQ_NUM, self.seq_num);
        w.timestamp(T_TRANSACT_TIME, self.transact_time);
        w.u64(T_CL_ORD_ID, self.cl_ord_id.get());
        w.u64(T_ORIG_CL_ORD_ID, self.orig_cl_ord_id.get());
        w.u32(T_SECURITY_ID, self.security_id.get());
        w.u16(T_CXL_REJ_REASON, self.cxl_rej_reason);
        w.u8(T_ORD_STATUS, self.ord_status.raw());
        w.u8(T_MARKET, self.market.raw());
    }
}

impl<'a> TlvDecode<'a> for CancelReject {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut m = CancelReject::default();
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_SEQ_NUM if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    m.seq_num = r.read_u64()?;
                }
                T_TRANSACT_TIME if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    m.transact_time = r.read_timestamp()?;
                }
                T_CL_ORD_ID if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    m.cl_ord_id = ClOrdID::new(r.read_u64()?);
                }
                T_ORIG_CL_ORD_ID if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    m.orig_cl_ord_id = ClOrdID::new(r.read_u64()?);
                }
                T_SECURITY_ID if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    m.security_id = SecurityID::new(r.read_u32()?);
                }
                T_CXL_REJ_REASON if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    m.cxl_rej_reason = r.read_u16()?;
                }
                T_ORD_STATUS if seen & (1 << 6) == 0 => {
                    seen |= 1 << 6;
                    m.ord_status = OrdStatus::from_raw(r.read_u8()?);
                }
                T_MARKET if seen & (1 << 7) == 0 => {
                    seen |= 1 << 7;
                    m.market = Market::from_raw(r.read_u8()?);
                }
                // 已见过的本消息已知 tag → 重复，拒绝（§8）
                T_SEQ_NUM | T_TRANSACT_TIME | T_CL_ORD_ID | T_ORIG_CL_ORD_ID | T_SECURITY_ID
                | T_CXL_REJ_REASON | T_ORD_STATUS | T_MARKET => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        for (bit, t) in REQ_BITS {
            if seen & (1 << bit) == 0 {
                return Err(Error::MissingRequiredField(*t));
            }
        }
        Ok(m)
    }
}
