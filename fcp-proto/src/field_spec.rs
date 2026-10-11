//! FastPath 布局元数据（FieldSpec）。
//!
//! 三重职责：① 手写防漂移——与 fbsdk_bin_v0.3.fbdl 对拍（xtask check-fbdl）；
//! ② golden bytes 锁定实际布局；③ Schema 协商 `WantDefine` 时生成 SchemaDefines 下发。
//! 与各消息编解码实现同步维护。

use flexbin::wire::WireType;

/// 字段在场性（bitmap 位按 optional 字段出现顺序从 0 分配）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Required,
    Optional(u8),
    /// 布局填充（必须写 0，读侧校验）
    Pad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldSpec {
    pub tag: u16,
    pub wire: WireType,
    pub offset: u16,
    pub size: u8,
    pub presence: Presence,
}

impl FieldSpec {
    pub const fn req(tag: u16, wire: WireType, offset: u16, size: u8) -> Self {
        FieldSpec {
            tag,
            wire,
            offset,
            size,
            presence: Presence::Required,
        }
    }

    pub const fn opt(tag: u16, wire: WireType, offset: u16, size: u8, bit: u8) -> Self {
        FieldSpec {
            tag,
            wire,
            offset,
            size,
            presence: Presence::Optional(bit),
        }
    }

    pub const fn pad(offset: u16, len: u8) -> Self {
        FieldSpec {
            tag: 0,
            wire: WireType::U8,
            offset,
            size: len,
            presence: Presence::Pad,
        }
    }
}
