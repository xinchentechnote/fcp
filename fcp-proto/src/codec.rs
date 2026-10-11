//! 编解码 trait 与整帧组帧/分发辅助。

use flexbin::fastpath::{FpReader, FpWriter};
use flexbin::frame::{self, Frame};
use flexbin::header::Flags;
use flexbin::limit::Limits;
use flexbin::tlv::{TlvReader, TlvWriter};
use flexbin::{Error, Result};

/// FastPath 编码能力（消息级常量即布局元数据）。
pub trait FastPathEncode {
    const MSG_TYPE: u16;
    const SCHEMA_ID: u16;
    const SCHEMA_VERSION: u16;
    const BLOCK_LENGTH: u16;
    fn encode_fp(&self, w: &mut FpWriter<'_>);
}

/// FastPath 解码能力。
pub trait FastPathDecode: Sized {
    fn decode_fp(r: &mut FpReader<'_>) -> Result<Self>;
}

/// TLV 编码能力（会话消息主模式；业务消息协商降级用）。
pub trait TlvEncode {
    fn encode_tlv(&self, w: &mut TlvWriter<'_>);
}

/// TLV 解码能力（生命周期参数使借用型消息——会话消息——可返回引用底层缓冲的字段）。
pub trait TlvDecode<'a>: Sized {
    fn decode_tlv(r: &mut TlvReader<'a>) -> Result<Self>;
}

/// 组完整 FastPath 帧：Header + schema_id Context + FastPath 体（§3.2：业务消息默认形态）。
pub fn encode_fastpath_frame<M: FastPathEncode>(m: &M, out: &mut Vec<u8>, with_crc: bool) {
    let st = frame::start(out, M::MSG_TYPE, Some(M::SCHEMA_ID as u64), Flags::FASTPATH);
    {
        let mut w = FpWriter::new(out);
        m.encode_fp(&mut w);
        w.finish(M::SCHEMA_VERSION);
    }
    frame::finish(out, st, with_crc);
}

/// 组完整 TLV 帧（会话消息）：Header + TLV 体，无 schema_id。
pub fn encode_tlv_frame<M: TlvEncode>(msg_type: u16, m: &M, out: &mut Vec<u8>, with_crc: bool) {
    let st = frame::start(out, msg_type, None, 0);
    {
        let mut w = TlvWriter::new(out);
        m.encode_tlv(&mut w);
    }
    frame::finish(out, st, with_crc);
}

/// 组业务消息的 TLV 降级帧（协商结果 EncodeMode=2 时使用，§9.10）。
pub fn encode_business_tlv_frame<M: FastPathEncode + TlvEncode>(
    m: &M,
    out: &mut Vec<u8>,
    with_crc: bool,
) {
    encode_tlv_frame(M::MSG_TYPE, m, out, with_crc)
}

/// FastPath 帧解码前置校验：schema_id 上下文必须存在且与消息 schema 一致。
pub fn check_fastpath_frame(frame: &Frame<'_>, expected_schema: u16) -> Result<()> {
    match frame.schema_id {
        Some(sid) if sid == expected_schema as u64 => Ok(()),
        Some(sid) => Err(Error::SchemaIdMismatch {
            expected: expected_schema,
            actual: sid as u16,
        }),
        None => Err(Error::SchemaIdMissing),
    }
}

/// 解码辅助：用默认限制构造 TlvReader。
pub fn tlv_reader<'a>(body: &'a [u8], limits: &Limits) -> TlvReader<'a> {
    TlvReader::new(body, limits)
}

/// 解码辅助：构造 FpReader。
pub fn fp_reader(body: &[u8]) -> Result<FpReader<'_>> {
    FpReader::new(body)
}
