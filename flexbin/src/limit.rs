//! 解码限制（design.md §14，默认值，部署可调整但不得取消校验）。

/// 解码上限集合。`Copy` 传递。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// body_length 上限（含 Optional Context）
    pub max_body: u32,
    /// 复合类型嵌套深度上限
    pub max_depth: u8,
    /// ARRAY / MAP count 上限
    pub max_count: u32,
    /// 单条消息字段总数上限（含嵌套）
    pub max_fields: u32,
    /// varint 最大字节数
    pub max_varint_bytes: u8,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_body: 1024 * 1024,
            max_depth: 16,
            max_count: 65535,
            max_fields: 4096,
            max_varint_bytes: 10,
        }
    }
}
