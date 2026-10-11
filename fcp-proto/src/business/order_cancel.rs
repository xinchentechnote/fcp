//! 撤单申报（0x41）——fbdl packet OrderCancel / 文档 §5.2。

use crate::codec::{FastPathDecode, FastPathEncode, TlvDecode, TlvEncode};
use crate::field_spec::FieldSpec;
use crate::tags;
use crate::types::*;
use flexbin::fastpath::{FpReader, FpWriter};
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::wire::WireType;
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x41;
pub const SCHEMA_ID: u16 = 0x102;
pub const SCHEMA_VERSION: u16 = 1;
pub const BLOCK_LENGTH: u16 = 40;

/// 布局元数据（SchemaDefines 下发与 xtask 对拍数据源，golden bytes 锁定）。
pub const FIELD_SPECS: &[FieldSpec] = &[
    FieldSpec::req(tags::SEQ_NUM, WireType::U64, 0, 8),
    FieldSpec::req(tags::CL_ORD_ID, WireType::U64, 8, 8),
    FieldSpec::req(tags::ORIG_CL_ORD_ID, WireType::U64, 16, 8),
    FieldSpec::req(tags::SECURITY_ID, WireType::U32, 24, 4),
    FieldSpec::req(tags::ACCOUNT_ID, WireType::U32, 28, 4),
    FieldSpec::req(tags::MARKET, WireType::U8, 32, 1),
    FieldSpec::req(tags::SIDE, WireType::U8, 33, 1),
    FieldSpec::pad(34, 6),
];

/// 撤单申报（全定长字段，`Copy`，解码零分配）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderCancel {
    pub seq_num: u64,
    pub cl_ord_id: ClOrdID,
    pub orig_cl_ord_id: ClOrdID,
    pub security_id: SecurityID,
    pub account_id: AccountID,
    pub market: Market,
    pub side: Side,
}

impl Default for OrderCancel {
    fn default() -> Self {
        OrderCancel {
            seq_num: 0,
            cl_ord_id: ClOrdID::new(0),
            orig_cl_ord_id: ClOrdID::new(0),
            security_id: SecurityID::new(0),
            account_id: AccountID::new(0),
            market: Market::Sse,
            side: Side::Buy,
        }
    }
}

impl FastPathEncode for OrderCancel {
    const MSG_TYPE: u16 = MSG_TYPE;
    const SCHEMA_ID: u16 = SCHEMA_ID;
    const SCHEMA_VERSION: u16 = SCHEMA_VERSION;
    const BLOCK_LENGTH: u16 = BLOCK_LENGTH;

    #[inline]
    fn encode_fp(&self, w: &mut FpWriter<'_>) {
        w.u64(self.seq_num);
        w.u64(self.cl_ord_id.get());
        w.u64(self.orig_cl_ord_id.get());
        w.u32(self.security_id.get());
        w.u32(self.account_id.get());
        w.u8(self.market.raw());
        w.u8(self.side.raw());
        w.pad(6);
    }
}

impl FastPathDecode for OrderCancel {
    #[inline]
    fn decode_fp(r: &mut FpReader<'_>) -> Result<Self> {
        let seq_num = r.u64()?;
        let cl_ord_id = ClOrdID::new(r.u64()?);
        let orig_cl_ord_id = ClOrdID::new(r.u64()?);
        let security_id = SecurityID::new(r.u32()?);
        let account_id = AccountID::new(r.u32()?);
        let market = Market::from_raw(r.u8()?);
        let side = Side::from_raw(r.u8()?);
        r.pad(6)?;
        Ok(OrderCancel {
            seq_num,
            cl_ord_id,
            orig_cl_ord_id,
            security_id,
            account_id,
            market,
            side,
        })
    }
}

// TLV 模式（协商降级 EncodeMode=2）

const T_SEQ_NUM: u64 = tags::SEQ_NUM as u64;
const T_CL_ORD_ID: u64 = tags::CL_ORD_ID as u64;
const T_ORIG_CL_ORD_ID: u64 = tags::ORIG_CL_ORD_ID as u64;
const T_SECURITY_ID: u64 = tags::SECURITY_ID as u64;
const T_ACCOUNT_ID: u64 = tags::ACCOUNT_ID as u64;
const T_MARKET: u64 = tags::MARKET as u64;
const T_SIDE: u64 = tags::SIDE as u64;

/// TLV 必填字段位表（bit 位与 seen 掩码一致）。
const REQ_BITS: &[(u32, u64)] = &[
    (0, T_SEQ_NUM),
    (1, T_CL_ORD_ID),
    (2, T_ORIG_CL_ORD_ID),
    (3, T_SECURITY_ID),
    (4, T_ACCOUNT_ID),
    (5, T_MARKET),
    (6, T_SIDE),
];

impl TlvEncode for OrderCancel {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u64(T_SEQ_NUM, self.seq_num);
        w.u64(T_CL_ORD_ID, self.cl_ord_id.get());
        w.u64(T_ORIG_CL_ORD_ID, self.orig_cl_ord_id.get());
        w.u32(T_SECURITY_ID, self.security_id.get());
        w.u32(T_ACCOUNT_ID, self.account_id.get());
        w.u8(T_MARKET, self.market.raw());
        w.u8(T_SIDE, self.side.raw());
    }
}

impl<'a> TlvDecode<'a> for OrderCancel {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut m = OrderCancel::default();
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_SEQ_NUM if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    m.seq_num = r.read_u64()?;
                }
                T_CL_ORD_ID if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    m.cl_ord_id = ClOrdID::new(r.read_u64()?);
                }
                T_ORIG_CL_ORD_ID if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    m.orig_cl_ord_id = ClOrdID::new(r.read_u64()?);
                }
                T_SECURITY_ID if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    m.security_id = SecurityID::new(r.read_u32()?);
                }
                T_ACCOUNT_ID if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    m.account_id = AccountID::new(r.read_u32()?);
                }
                T_MARKET if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    m.market = Market::from_raw(r.read_u8()?);
                }
                T_SIDE if seen & (1 << 6) == 0 => {
                    seen |= 1 << 6;
                    m.side = Side::from_raw(r.read_u8()?);
                }
                // 已见过的本消息已知 tag → 重复，拒绝（§8）
                T_SEQ_NUM | T_CL_ORD_ID | T_ORIG_CL_ORD_ID | T_SECURITY_ID | T_ACCOUNT_ID
                | T_MARKET | T_SIDE => return Err(Error::DuplicateTag(tag)),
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
