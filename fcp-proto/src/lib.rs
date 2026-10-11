//! # fcp-proto
//!
//! FB-SDK v0.3-draft 柜台交易 SDK 协议消息层（手写实现，见 rust-design.md §4）。
//!
//! * 业务消息（0x0040-0x0044）：FastPath 主模式 + TLV 协商降级模式，全 `Copy` 零分配解码
//! * 会话消息（0x0046-0x004E）：TLV 模式，借用解码
//! * tag 注册表与布局元数据（FIELD_SPECS）与 `fbsdk_bin_v0.3.fbdl` 由 xtask 对拍锁定

#![forbid(unsafe_code)]

pub mod business;
pub mod codec;
pub mod field_spec;
pub mod session;
pub mod tags;
pub mod types;

pub use business::FbSdkMsg;
pub use codec::{
    encode_business_tlv_frame, encode_fastpath_frame, encode_tlv_frame, FastPathDecode,
    FastPathEncode, TlvDecode, TlvEncode,
};
pub use field_spec::{FieldSpec, Presence};
pub use flexbin::{Decimal, Error, Result, Timestamp};
pub use session::SessionMsg;
pub use types::*;

use flexbin::frame::Frame;
use flexbin::limit::Limits;
use std::collections::HashMap;

/// 消息类型（§3.1；0x0045 OrderReject 预留未定义）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MsgType {
    NewOrderSingle,
    OrderCancel,
    OrderConfirm,
    CancelReject,
    Trade,
    Logon,
    LogonRsp,
    Logout,
    Heartbeat,
    ReportSync,
    ReportSyncRsp,
    Reject,
    SchemaNegotiate,
    SchemaNegotiateRsp,
    QueryAccount,
    QueryAccountRsp,
    QueryPosition,
    QueryPositionRsp,
    QueryOrder,
    QueryOrderRsp,
    QueryTrade,
    QueryTradeRsp,
}

impl MsgType {
    pub const fn id(self) -> u16 {
        match self {
            MsgType::NewOrderSingle => 0x0040,
            MsgType::OrderCancel => 0x0041,
            MsgType::OrderConfirm => 0x0042,
            MsgType::CancelReject => 0x0043,
            MsgType::Trade => 0x0044,
            MsgType::Logon => 0x0046,
            MsgType::LogonRsp => 0x0047,
            MsgType::Logout => 0x0048,
            MsgType::Heartbeat => 0x0049,
            MsgType::ReportSync => 0x004A,
            MsgType::ReportSyncRsp => 0x004B,
            MsgType::Reject => 0x004C,
            MsgType::SchemaNegotiate => 0x004D,
            MsgType::SchemaNegotiateRsp => 0x004E,
            MsgType::QueryAccount => 0x0050,
            MsgType::QueryAccountRsp => 0x0051,
            MsgType::QueryPosition => 0x0052,
            MsgType::QueryPositionRsp => 0x0053,
            MsgType::QueryOrder => 0x0054,
            MsgType::QueryOrderRsp => 0x0055,
            MsgType::QueryTrade => 0x0056,
            MsgType::QueryTradeRsp => 0x0057,
        }
    }

    pub fn from_id(id: u16) -> Option<Self> {
        Some(match id {
            0x0040 => MsgType::NewOrderSingle,
            0x0041 => MsgType::OrderCancel,
            0x0042 => MsgType::OrderConfirm,
            0x0043 => MsgType::CancelReject,
            0x0044 => MsgType::Trade,
            0x0046 => MsgType::Logon,
            0x0047 => MsgType::LogonRsp,
            0x0048 => MsgType::Logout,
            0x0049 => MsgType::Heartbeat,
            0x004A => MsgType::ReportSync,
            0x004B => MsgType::ReportSyncRsp,
            0x004C => MsgType::Reject,
            0x004D => MsgType::SchemaNegotiate,
            0x004E => MsgType::SchemaNegotiateRsp,
            0x0050 => MsgType::QueryAccount,
            0x0051 => MsgType::QueryAccountRsp,
            0x0052 => MsgType::QueryPosition,
            0x0053 => MsgType::QueryPositionRsp,
            0x0054 => MsgType::QueryOrder,
            0x0055 => MsgType::QueryOrderRsp,
            0x0056 => MsgType::QueryTrade,
            0x0057 => MsgType::QueryTradeRsp,
            _ => return None,
        })
    }

    /// 全部已定义消息——xtask 对拍数据源。
    pub const ALL: &[MsgType] = &[
        MsgType::NewOrderSingle,
        MsgType::OrderCancel,
        MsgType::OrderConfirm,
        MsgType::CancelReject,
        MsgType::Trade,
        MsgType::Logon,
        MsgType::LogonRsp,
        MsgType::Logout,
        MsgType::Heartbeat,
        MsgType::ReportSync,
        MsgType::ReportSyncRsp,
        MsgType::Reject,
        MsgType::SchemaNegotiate,
        MsgType::SchemaNegotiateRsp,
        MsgType::QueryAccount,
        MsgType::QueryAccountRsp,
        MsgType::QueryPosition,
        MsgType::QueryPositionRsp,
        MsgType::QueryOrder,
        MsgType::QueryOrderRsp,
        MsgType::QueryTrade,
        MsgType::QueryTradeRsp,
    ];
}

/// Schema 协商结果（§9.10）：msg_type → 编码模式。
///
/// 未登记的消息按协议默认规则处理（业务=FastPath，会话=TLV）。
#[derive(Clone, Debug, Default)]
pub struct EncodingPlan {
    map: HashMap<u16, EncodeMode>,
}

impl EncodingPlan {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, msg_type: u16, mode: EncodeMode) {
        self.map.insert(msg_type, mode);
    }

    pub fn get(&self, msg_type: u16) -> Option<EncodeMode> {
        self.map.get(&msg_type).copied()
    }
}

/// 整帧解码结果：业务 / 会话二分。
#[derive(Clone, Debug, PartialEq)]
pub enum Incoming<'a> {
    Business(FbSdkMsg),
    Session(SessionMsg<'a>),
}

/// 整帧解码总入口。
///
/// 会话消息（0x0046-0x004E）走 TLV；业务消息按帧 flags.bit4 选择 FastPath / TLV
/// （严格应按 `EncodingPlan`——SDK 阶段接入，此处以帧自带模式为准）。
pub fn decode<'a>(frame: &'a Frame<'_>, limits: &Limits) -> Result<Incoming<'a>> {
    let mt = frame.header.msg_type;
    if (0x0046..=0x0057).contains(&mt) {
        Ok(Incoming::Session(SessionMsg::decode(
            mt, frame.body, limits,
        )?))
    } else {
        Ok(Incoming::Business(FbSdkMsg::decode(frame, limits)?))
    }
}
