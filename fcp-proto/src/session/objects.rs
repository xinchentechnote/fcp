//! 嵌套 OBJECT 结构（TLV；字段仅引用注册表 tag，§9.10.2）。
//!
//! 同模块多结构的 tag 常量按结构缩写作前缀，避免撞名。

use crate::codec::{TlvDecode, TlvEncode};
use crate::tags;
use crate::types::*;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

// ================================================================ AccountBinding

const AB_T_ACCOUNT_ID: u64 = tags::ACCOUNT_ID as u64;
const AB_T_MARKET: u64 = tags::MARKET as u64;
const AB_T_ACCOUNT_CODE: u64 = tags::ACCOUNT_CODE as u64;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const ACCOUNT_BINDING_TAGS: &[u16] = &[9, 5, 30];

/// 账户绑定（LogonRsp 嵌套，OBJECT）。
#[derive(Clone, Debug, PartialEq)]
pub struct AccountBinding<'a> {
    pub account_id: AccountID,
    pub market: Market,
    pub account_code: &'a str,
}

impl TlvEncode for AccountBinding<'_> {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u32(AB_T_ACCOUNT_ID, self.account_id.get());
        w.u8(AB_T_MARKET, self.market.raw());
        w.utf8(AB_T_ACCOUNT_CODE, self.account_code);
    }
}

impl<'a> TlvDecode<'a> for AccountBinding<'a> {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut account_id: Option<AccountID> = None;
        let mut market: Option<Market> = None;
        let mut account_code: Option<&'a str> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                AB_T_ACCOUNT_ID if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    account_id = Some(AccountID::new(r.read_u32()?));
                }
                AB_T_MARKET if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    market = Some(Market::from_raw(r.read_u8()?));
                }
                AB_T_ACCOUNT_CODE if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    account_code = Some(r.read_utf8()?);
                }
                // 已见过的已知 tag → 重复，拒绝（§8）
                AB_T_ACCOUNT_ID | AB_T_MARKET | AB_T_ACCOUNT_CODE => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        Ok(Self {
            account_id: account_id.ok_or(Error::MissingRequiredField(AB_T_ACCOUNT_ID))?,
            market: market.ok_or(Error::MissingRequiredField(AB_T_MARKET))?,
            account_code: account_code.ok_or(Error::MissingRequiredField(AB_T_ACCOUNT_CODE))?,
        })
    }
}

// ================================================================ SchemaCap

const SC_T_SCHEMA_ID: u64 = tags::SCHEMA_ID as u64;
const SC_T_VER_MAX: u64 = tags::VER_MAX as u64;
const SC_T_VER_MIN: u64 = tags::VER_MIN as u64;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const SCHEMA_CAP_TAGS: &[u16] = &[39, 40, 41];

/// Schema 能力（SchemaNegotiate 嵌套，OBJECT）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SchemaCap {
    pub schema_id: u16,
    pub ver_max: u16,
    pub ver_min: u16,
}

impl TlvEncode for SchemaCap {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u16(SC_T_SCHEMA_ID, self.schema_id);
        w.u16(SC_T_VER_MAX, self.ver_max);
        w.u16(SC_T_VER_MIN, self.ver_min);
    }
}

impl<'a> TlvDecode<'a> for SchemaCap {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut schema_id: Option<u16> = None;
        let mut ver_max: Option<u16> = None;
        let mut ver_min: Option<u16> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                SC_T_SCHEMA_ID if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    schema_id = Some(r.read_u16()?);
                }
                SC_T_VER_MAX if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    ver_max = Some(r.read_u16()?);
                }
                SC_T_VER_MIN if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    ver_min = Some(r.read_u16()?);
                }
                SC_T_SCHEMA_ID | SC_T_VER_MAX | SC_T_VER_MIN => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        Ok(Self {
            schema_id: schema_id.ok_or(Error::MissingRequiredField(SC_T_SCHEMA_ID))?,
            ver_max: ver_max.ok_or(Error::MissingRequiredField(SC_T_VER_MAX))?,
            ver_min: ver_min.ok_or(Error::MissingRequiredField(SC_T_VER_MIN))?,
        })
    }
}

// ================================================================ NegotResult

const NR_T_MSG_TYPE: u64 = tags::MSG_TYPE as u64;
const NR_T_ENCODE_MODE: u64 = tags::ENCODE_MODE as u64;
const NR_T_SCHEMA_ID: u64 = tags::SCHEMA_ID as u64;
const NR_T_SCHEMA_VER: u64 = tags::SCHEMA_VER as u64;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const NEGOT_RESULT_TAGS: &[u16] = &[44, 45, 39, 46];

/// 协商结果（SchemaNegotiateRsp 嵌套，OBJECT）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NegotResult {
    pub msg_type: u16,
    pub encode_mode: EncodeMode,
    /// TLV/禁用时缺省
    pub schema_id: Option<u16>,
    /// 选定版本
    pub schema_ver: Option<u16>,
}

impl TlvEncode for NegotResult {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u16(NR_T_MSG_TYPE, self.msg_type);
        w.u8(NR_T_ENCODE_MODE, self.encode_mode.raw());
        if let Some(v) = self.schema_id {
            w.u16(NR_T_SCHEMA_ID, v);
        }
        if let Some(v) = self.schema_ver {
            w.u16(NR_T_SCHEMA_VER, v);
        }
    }
}

impl<'a> TlvDecode<'a> for NegotResult {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut msg_type: Option<u16> = None;
        let mut encode_mode: Option<EncodeMode> = None;
        let mut schema_id: Option<u16> = None;
        let mut schema_ver: Option<u16> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                NR_T_MSG_TYPE if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    msg_type = Some(r.read_u16()?);
                }
                NR_T_ENCODE_MODE if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    encode_mode = Some(EncodeMode::from_raw(r.read_u8()?));
                }
                NR_T_SCHEMA_ID if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    schema_id = Some(r.read_u16()?);
                }
                NR_T_SCHEMA_VER if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    schema_ver = Some(r.read_u16()?);
                }
                NR_T_MSG_TYPE | NR_T_ENCODE_MODE | NR_T_SCHEMA_ID | NR_T_SCHEMA_VER => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        Ok(Self {
            msg_type: msg_type.ok_or(Error::MissingRequiredField(NR_T_MSG_TYPE))?,
            encode_mode: encode_mode.ok_or(Error::MissingRequiredField(NR_T_ENCODE_MODE))?,
            schema_id,
            schema_ver,
        })
    }
}

// ================================================================ FieldDef

const FD_T_FIELD_TAG: u64 = tags::FIELD_TAG as u64;
const FD_T_FIELD_TYPE_ID: u64 = tags::FIELD_TYPE_ID as u64;
const FD_T_FIELD_OFFSET: u64 = tags::FIELD_OFFSET as u64;
const FD_T_FIELD_SIZE: u64 = tags::FIELD_SIZE as u64;
const FD_T_FIELD_PRESENCE: u64 = tags::FIELD_PRESENCE as u64;
const FD_T_FIELD_NAME: u64 = tags::FIELD_NAME as u64;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const FIELD_DEF_TAGS: &[u16] = &[51, 52, 53, 54, 55, 56];

/// 字段定义（SchemaDefine 嵌套，OBJECT）。
#[derive(Clone, Debug, PartialEq)]
pub struct FieldDef<'a> {
    pub field_tag: u16,
    /// FlexBin 类型 ID（0x01-0x0E）
    pub field_type_id: u8,
    pub field_offset: u16,
    /// 字节长度（未知 Tag 凭此跳过）
    pub field_size: u8,
    /// 0=必填 1=optional
    pub field_presence: u8,
    /// 诊断名
    pub field_name: Option<&'a str>,
}

impl TlvEncode for FieldDef<'_> {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u16(FD_T_FIELD_TAG, self.field_tag);
        w.u8(FD_T_FIELD_TYPE_ID, self.field_type_id);
        w.u16(FD_T_FIELD_OFFSET, self.field_offset);
        w.u8(FD_T_FIELD_SIZE, self.field_size);
        w.u8(FD_T_FIELD_PRESENCE, self.field_presence);
        if let Some(v) = self.field_name {
            w.utf8(FD_T_FIELD_NAME, v);
        }
    }
}

impl<'a> TlvDecode<'a> for FieldDef<'a> {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut field_tag: Option<u16> = None;
        let mut field_type_id: Option<u8> = None;
        let mut field_offset: Option<u16> = None;
        let mut field_size: Option<u8> = None;
        let mut field_presence: Option<u8> = None;
        let mut field_name: Option<&'a str> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                FD_T_FIELD_TAG if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    field_tag = Some(r.read_u16()?);
                }
                FD_T_FIELD_TYPE_ID if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    field_type_id = Some(r.read_u8()?);
                }
                FD_T_FIELD_OFFSET if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    field_offset = Some(r.read_u16()?);
                }
                FD_T_FIELD_SIZE if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    field_size = Some(r.read_u8()?);
                }
                FD_T_FIELD_PRESENCE if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    field_presence = Some(r.read_u8()?);
                }
                FD_T_FIELD_NAME if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    field_name = Some(r.read_utf8()?);
                }
                FD_T_FIELD_TAG | FD_T_FIELD_TYPE_ID | FD_T_FIELD_OFFSET | FD_T_FIELD_SIZE
                | FD_T_FIELD_PRESENCE | FD_T_FIELD_NAME => return Err(Error::DuplicateTag(tag)),
                _ => r.skip()?,
            }
        }
        Ok(Self {
            field_tag: field_tag.ok_or(Error::MissingRequiredField(FD_T_FIELD_TAG))?,
            field_type_id: field_type_id.ok_or(Error::MissingRequiredField(FD_T_FIELD_TYPE_ID))?,
            field_offset: field_offset.ok_or(Error::MissingRequiredField(FD_T_FIELD_OFFSET))?,
            field_size: field_size.ok_or(Error::MissingRequiredField(FD_T_FIELD_SIZE))?,
            field_presence: field_presence
                .ok_or(Error::MissingRequiredField(FD_T_FIELD_PRESENCE))?,
            field_name,
        })
    }
}

// ================================================================ SchemaDefine

const SD_T_SCHEMA_ID: u64 = tags::SCHEMA_ID as u64;
const SD_T_SCHEMA_VER: u64 = tags::SCHEMA_VER as u64;
const SD_T_MSG_TYPE: u64 = tags::MSG_TYPE as u64;
const SD_T_BLOCK_LENGTH: u64 = tags::BLOCK_LENGTH as u64;
const SD_T_BITMAP_CAP: u64 = tags::BITMAP_CAP as u64;
const SD_T_FIELDS: u64 = tags::FIELDS as u64;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const SCHEMA_DEFINE_TAGS: &[u16] = &[39, 46, 44, 48, 49, 50];

/// Schema 定义（SchemaNegotiateRsp 嵌套，OBJECT）。
#[derive(Clone, Debug, PartialEq)]
pub struct SchemaDefine<'a> {
    pub schema_id: u16,
    pub schema_ver: u16,
    pub msg_type: u16,
    pub block_length: u16,
    /// presence bitmap 容量（字节）
    pub bitmap_cap: u16,
    pub fields: Vec<FieldDef<'a>>,
}

impl TlvEncode for SchemaDefine<'_> {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.u16(SD_T_SCHEMA_ID, self.schema_id);
        w.u16(SD_T_SCHEMA_VER, self.schema_ver);
        w.u16(SD_T_MSG_TYPE, self.msg_type);
        w.u16(SD_T_BLOCK_LENGTH, self.block_length);
        w.u16(SD_T_BITMAP_CAP, self.bitmap_cap);
        w.array_objects(SD_T_FIELDS, self.fields.len(), |i, ww| {
            self.fields[i].encode_tlv(ww)
        });
    }
}

impl<'a> TlvDecode<'a> for SchemaDefine<'a> {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut schema_id: Option<u16> = None;
        let mut schema_ver: Option<u16> = None;
        let mut msg_type: Option<u16> = None;
        let mut block_length: Option<u16> = None;
        let mut bitmap_cap: Option<u16> = None;
        let mut fields: Option<Vec<FieldDef<'a>>> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                SD_T_SCHEMA_ID if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    schema_id = Some(r.read_u16()?);
                }
                SD_T_SCHEMA_VER if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    schema_ver = Some(r.read_u16()?);
                }
                SD_T_MSG_TYPE if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    msg_type = Some(r.read_u16()?);
                }
                SD_T_BLOCK_LENGTH if seen & (1 << 3) == 0 => {
                    seen |= 1 << 3;
                    block_length = Some(r.read_u16()?);
                }
                SD_T_BITMAP_CAP if seen & (1 << 4) == 0 => {
                    seen |= 1 << 4;
                    bitmap_cap = Some(r.read_u16()?);
                }
                SD_T_FIELDS if seen & (1 << 5) == 0 => {
                    seen |= 1 << 5;
                    let lim = r.limits();
                    let mut arr = r.read_array()?;
                    let mut v = Vec::with_capacity(arr.remaining() as usize);
                    while let Some(elem) = arr.next_element()? {
                        v.push(<FieldDef<'a> as TlvDecode<'a>>::decode_tlv(
                            &mut TlvReader::new(elem, &lim),
                        )?);
                    }
                    fields = Some(v);
                }
                SD_T_SCHEMA_ID | SD_T_SCHEMA_VER | SD_T_MSG_TYPE | SD_T_BLOCK_LENGTH
                | SD_T_BITMAP_CAP | SD_T_FIELDS => return Err(Error::DuplicateTag(tag)),
                _ => r.skip()?,
            }
        }
        Ok(Self {
            schema_id: schema_id.ok_or(Error::MissingRequiredField(SD_T_SCHEMA_ID))?,
            schema_ver: schema_ver.ok_or(Error::MissingRequiredField(SD_T_SCHEMA_VER))?,
            msg_type: msg_type.ok_or(Error::MissingRequiredField(SD_T_MSG_TYPE))?,
            block_length: block_length.ok_or(Error::MissingRequiredField(SD_T_BLOCK_LENGTH))?,
            bitmap_cap: bitmap_cap.ok_or(Error::MissingRequiredField(SD_T_BITMAP_CAP))?,
            fields: fields.ok_or(Error::MissingRequiredField(SD_T_FIELDS))?,
        })
    }
}
