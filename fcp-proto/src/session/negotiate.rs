//! Schema 协商（0x4D）——文档 §9.10。

const T_SCHEMA_CAPS: u64 = tags::SCHEMA_CAPS as u64;
const T_WANT_DEFINE: u64 = tags::WANT_DEFINE as u64;

use crate::codec::{TlvDecode, TlvEncode};
use crate::session::objects::*;
use crate::tags;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

pub const MSG_TYPE: u16 = 0x4D;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS: &[u16] = &[38, 42];

/// Schema 协商（TLV 模式；借用解码：字符串/数组引用底层缓冲）。
#[derive(Clone, Debug, PartialEq)]
pub struct SchemaNegotiate {
    pub schema_caps: Vec<SchemaCap>,
    pub want_define: Option<bool>,
}

impl TlvEncode for SchemaNegotiate {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.array_objects(T_SCHEMA_CAPS, self.schema_caps.len(), |i, ww| {
            self.schema_caps[i].encode_tlv(ww)
        });
        if let Some(v) = self.want_define {
            w.bool(T_WANT_DEFINE, v);
        }
    }
}

impl<'a> TlvDecode<'a> for SchemaNegotiate {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut schema_caps: Option<Vec<SchemaCap>> = None;
        let mut want_define: Option<bool> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_SCHEMA_CAPS if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    let lim = r.limits();
                    let mut arr = r.read_array()?;
                    let mut v = Vec::with_capacity(arr.remaining() as usize);
                    while let Some(elem) = arr.next_element()? {
                        v.push(<SchemaCap as TlvDecode<'a>>::decode_tlv(
                            &mut TlvReader::new(elem, &lim),
                        )?);
                    }
                    schema_caps = Some(v);
                }
                T_WANT_DEFINE if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    want_define = Some(r.read_bool()?);
                }
                // 已见过的已知 tag → 重复，拒绝（§8）
                T_SCHEMA_CAPS | T_WANT_DEFINE => return Err(Error::DuplicateTag(tag)),
                _ => r.skip()?,
            }
        }
        Ok(Self {
            schema_caps: schema_caps.ok_or(Error::MissingRequiredField(T_SCHEMA_CAPS))?,
            want_define,
        })
    }
}

const T_NEGOT_RESULTS: u64 = tags::NEGOT_RESULTS as u64;
const T_SCHEMA_DEFINES: u64 = tags::SCHEMA_DEFINES as u64;
const T_TEXT: u64 = tags::TEXT as u64;

// Schema 协商应答（0x4E）——文档 §9.10。

pub const MSG_TYPE_RSP: u16 = 0x4E;

/// 字段 Tag 序列（xtask 对拍数据源）。
pub const TAGS_RSP: &[u16] = &[43, 47, 24];

/// Schema 协商应答（TLV 模式；借用解码：字符串/数组引用底层缓冲）。
#[derive(Clone, Debug, PartialEq)]
pub struct SchemaNegotiateRsp<'a> {
    pub negot_results: Vec<NegotResult>,
    pub schema_defines: Vec<SchemaDefine<'a>>,
    pub text: Option<&'a str>,
}

impl<'a> TlvEncode for SchemaNegotiateRsp<'a> {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>) {
        w.array_objects(T_NEGOT_RESULTS, self.negot_results.len(), |i, ww| {
            self.negot_results[i].encode_tlv(ww)
        });
        w.array_objects(T_SCHEMA_DEFINES, self.schema_defines.len(), |i, ww| {
            self.schema_defines[i].encode_tlv(ww)
        });
        if let Some(v) = self.text {
            w.utf8(T_TEXT, v);
        }
    }
}

impl<'a> TlvDecode<'a> for SchemaNegotiateRsp<'a> {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self> {
        let mut negot_results: Option<Vec<NegotResult>> = None;
        let mut schema_defines: Option<Vec<SchemaDefine<'a>>> = None;
        let mut text: Option<&'a str> = None;
        let mut seen = 0u32;
        while let Some((tag, _)) = r.next_field()? {
            match tag {
                T_NEGOT_RESULTS if seen & (1 << 0) == 0 => {
                    seen |= 1 << 0;
                    let lim = r.limits();
                    let mut arr = r.read_array()?;
                    let mut v = Vec::with_capacity(arr.remaining() as usize);
                    while let Some(elem) = arr.next_element()? {
                        v.push(<NegotResult as TlvDecode<'a>>::decode_tlv(
                            &mut TlvReader::new(elem, &lim),
                        )?);
                    }
                    negot_results = Some(v);
                }
                T_SCHEMA_DEFINES if seen & (1 << 1) == 0 => {
                    seen |= 1 << 1;
                    let lim = r.limits();
                    let mut arr = r.read_array()?;
                    let mut v = Vec::with_capacity(arr.remaining() as usize);
                    while let Some(elem) = arr.next_element()? {
                        v.push(<SchemaDefine<'a> as TlvDecode<'a>>::decode_tlv(
                            &mut TlvReader::new(elem, &lim),
                        )?);
                    }
                    schema_defines = Some(v);
                }
                T_TEXT if seen & (1 << 2) == 0 => {
                    seen |= 1 << 2;
                    text = Some(r.read_utf8()?);
                }
                // 已见过的已知 tag → 重复，拒绝（§8）
                T_NEGOT_RESULTS | T_SCHEMA_DEFINES | T_TEXT => {
                    return Err(Error::DuplicateTag(tag))
                }
                _ => r.skip()?,
            }
        }
        Ok(Self {
            negot_results: negot_results.ok_or(Error::MissingRequiredField(T_NEGOT_RESULTS))?,
            schema_defines: schema_defines.ok_or(Error::MissingRequiredField(T_SCHEMA_DEFINES))?,
            text,
        })
    }
}
