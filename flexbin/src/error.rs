//! 错误类型（design.md §14：一切越界与超限必须返回错误，不得部分解析）。

use core::fmt;

/// FlexBin 编解码错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// 缓冲区不足
    Truncated,
    /// magic 不符（携带实际读到的值）
    BadMagic(u16),
    /// flags 含未知/预留位为 1（design.md §6.5）
    ReservedFlagBits(u16),
    /// varint 超过长度上限（默认 10 字节）
    VarintTooLong,
    /// varint 数值超出 u64
    VarintOverflow,
    /// varint 非最短编码（overlong，design.md §5）
    OverlongVarint,
    /// type ID 落入永久保留区 0x0F-0x7F（§9.2）
    ReservedType(u8),
    /// 字段线型与读取方法不符
    UnexpectedWireType { expected: u8, actual: u8 },
    /// STRING_UTF8 非法 UTF-8
    InvalidUtf8,
    /// BOOL 非 0/1（§5）
    NonCanonicalBool(u8),
    /// 同一层级 tag 重复（§8）
    DuplicateTag(u64),
    /// 嵌套深度超限
    DepthLimitExceeded(u8),
    /// ARRAY/MAP count 超限
    CountLimitExceeded,
    /// 单消息字段数超限
    FieldLimitExceeded,
    /// body_length 超限
    BodyTooLarge { actual: u32, max: u32 },
    /// CRC-32C 校验失败
    CrcMismatch { expected: u32, actual: u32 },
    /// 填充字节非 0（§11.4）
    DirtyPadding,
    /// FastPath 消息 block_length 小于本端 schema 需求（§11.5）
    BlockLengthTooSmall { got: u16, need: u16 },
    /// TLV 必填字段缺失（携带 tag）
    MissingRequiredField(u64),
    /// 读取值前未消费字段头 / 无待读字段
    NoPendingField,
    /// 未知消息类型（业务分发层）
    UnknownMsgType(u16),
    /// FastPath 消息缺少 schema_id 上下文
    SchemaIdMissing,
    /// schema_id 与消息类型不符
    SchemaIdMismatch { expected: u16, actual: u16 },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Truncated => write!(f, "buffer truncated"),
            Error::BadMagic(v) => write!(f, "bad magic: 0x{v:04X}"),
            Error::ReservedFlagBits(v) => write!(f, "reserved flag bits set: 0x{v:04X}"),
            Error::VarintTooLong => write!(f, "varint exceeds max length"),
            Error::VarintOverflow => write!(f, "varint overflows u64"),
            Error::OverlongVarint => write!(f, "non-minimal (overlong) varint"),
            Error::ReservedType(t) => write!(f, "type id in reserved range 0x0F-0x7F: 0x{t:02X}"),
            Error::UnexpectedWireType { expected, actual } => {
                write!(
                    f,
                    "wire type mismatch: expected 0x{expected:02X}, got 0x{actual:02X}"
                )
            }
            Error::InvalidUtf8 => write!(f, "invalid UTF-8 in STRING_UTF8"),
            Error::NonCanonicalBool(v) => write!(f, "BOOL must be 0/1, got 0x{v:02X}"),
            Error::DuplicateTag(tag) => write!(f, "duplicate tag: {tag}"),
            Error::DepthLimitExceeded(d) => write!(f, "nesting depth exceeds limit: {d}"),
            Error::CountLimitExceeded => write!(f, "array/map count exceeds limit"),
            Error::FieldLimitExceeded => write!(f, "field count exceeds limit"),
            Error::BodyTooLarge { actual, max } => {
                write!(f, "body_length {actual} exceeds limit {max}")
            }
            Error::CrcMismatch { expected, actual } => {
                write!(
                    f,
                    "CRC-32C mismatch: expected 0x{expected:08X}, got 0x{actual:08X}"
                )
            }
            Error::DirtyPadding => write!(f, "non-zero padding bytes"),
            Error::BlockLengthTooSmall { got, need } => {
                write!(f, "block_length {got} smaller than required {need}")
            }
            Error::MissingRequiredField(tag) => write!(f, "missing required field, tag {tag}"),
            Error::NoPendingField => write!(f, "no pending field value to read"),
            Error::UnknownMsgType(t) => write!(f, "unknown msg_type: 0x{t:04X}"),
            Error::SchemaIdMissing => write!(f, "FastPath message missing schema_id context"),
            Error::SchemaIdMismatch { expected, actual } => {
                write!(
                    f,
                    "schema_id mismatch: expected 0x{expected:04X}, got 0x{actual:04X}"
                )
            }
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = core::result::Result<T, Error>;
