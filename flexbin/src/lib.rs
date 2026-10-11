//! # flexbin
//!
//! FlexBin v1.0-draft2 二进制协议编码核心（见仓库 design.md）。
//!
//! * 帧结构：`Header(12B) + Optional Context + Body + Trailer(可选 CRC-32C)`
//! * 双编码模式：TLV（自描述，§8-§10）与 FastPath（定长布局，§11）
//! * 全部同步、零外部依赖；热路径无分配
//!
//! 本 crate 与具体业务协议无关；FB-SDK 消息层见 `fcp-proto`。

#![forbid(unsafe_code)]

pub mod crc;
pub mod error;
pub mod fastpath;
pub mod frame;
pub mod header;
pub mod limit;
pub mod tlv;
pub mod types;
pub mod varint;
pub mod wire;

pub use error::{Error, Result};
pub use types::{Decimal, Timestamp};
