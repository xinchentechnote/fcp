//! 会话消息（0x0046-0x004E，TLV 模式，借用解码）。

pub mod heartbeat;
pub mod logon;
pub mod logon_rsp;
pub mod logout;
pub mod negotiate;
pub mod objects;
pub mod query_account;
pub mod query_account_rsp;
pub mod query_order;
pub mod query_order_rsp;
pub mod query_position;
pub mod query_position_rsp;
pub mod query_trade;
pub mod query_trade_rsp;
pub mod reject;
pub mod report_sync;
pub mod report_sync_rsp;

pub use heartbeat::Heartbeat;
pub use logon::Logon;
pub use logon_rsp::LogonRsp;
pub use logout::Logout;
pub use negotiate::{SchemaNegotiate, SchemaNegotiateRsp};
pub use query_account::QueryAccount;
pub use query_account_rsp::QueryAccountRsp;
pub use query_order::QueryOrder;
pub use query_order_rsp::QueryOrderRsp;
pub use query_position::QueryPosition;
pub use query_position_rsp::QueryPositionRsp;
pub use query_trade::QueryTrade;
pub use query_trade_rsp::QueryTradeRsp;
pub use reject::Reject;
pub use report_sync::ReportSync;
pub use report_sync_rsp::ReportSyncRsp;

use crate::codec::TlvDecode;
use flexbin::limit::Limits;
use flexbin::tlv::TlvReader;
use flexbin::{Error, Result};

/// 会话消息枚举（借用：字符串/数组引用底层读缓冲）。
#[derive(Clone, Debug, PartialEq)]
pub enum SessionMsg<'a> {
    Logon(Logon<'a>),
    LogonRsp(LogonRsp<'a>),
    Logout(Logout<'a>),
    Heartbeat(Heartbeat),
    ReportSync(ReportSync),
    ReportSyncRsp(ReportSyncRsp<'a>),
    Reject(Reject<'a>),
    SchemaNegotiate(SchemaNegotiate),
    SchemaNegotiateRsp(SchemaNegotiateRsp<'a>),
    QueryAccount(QueryAccount),
    QueryAccountRsp(QueryAccountRsp<'a>),
    QueryPosition(QueryPosition),
    QueryPositionRsp(QueryPositionRsp),
    QueryOrder(QueryOrder),
    QueryOrderRsp(QueryOrderRsp),
    QueryTrade(QueryTrade),
    QueryTradeRsp(QueryTradeRsp),
}

impl<'a> SessionMsg<'a> {
    /// 从帧解码（会话消息恒为 TLV 模式）。
    pub fn decode(msg_type: u16, body: &'a [u8], limits: &Limits) -> Result<Self> {
        let mut r = TlvReader::new(body, limits);
        match msg_type {
            logon::MSG_TYPE => Ok(SessionMsg::Logon(Logon::decode_tlv(&mut r)?)),
            logon_rsp::MSG_TYPE => Ok(SessionMsg::LogonRsp(LogonRsp::decode_tlv(&mut r)?)),
            logout::MSG_TYPE => Ok(SessionMsg::Logout(Logout::decode_tlv(&mut r)?)),
            heartbeat::MSG_TYPE => Ok(SessionMsg::Heartbeat(Heartbeat::decode_tlv(&mut r)?)),
            report_sync::MSG_TYPE => Ok(SessionMsg::ReportSync(ReportSync::decode_tlv(&mut r)?)),
            report_sync_rsp::MSG_TYPE => Ok(SessionMsg::ReportSyncRsp(ReportSyncRsp::decode_tlv(
                &mut r,
            )?)),
            reject::MSG_TYPE => Ok(SessionMsg::Reject(Reject::decode_tlv(&mut r)?)),
            negotiate::MSG_TYPE => Ok(SessionMsg::SchemaNegotiate(SchemaNegotiate::decode_tlv(
                &mut r,
            )?)),
            negotiate::MSG_TYPE_RSP => Ok(SessionMsg::SchemaNegotiateRsp(
                SchemaNegotiateRsp::decode_tlv(&mut r)?,
            )),
            query_account::MSG_TYPE => {
                Ok(SessionMsg::QueryAccount(QueryAccount::decode_tlv(&mut r)?))
            }
            query_account_rsp::MSG_TYPE => Ok(SessionMsg::QueryAccountRsp(
                QueryAccountRsp::decode_tlv(&mut r)?,
            )),
            query_position::MSG_TYPE => Ok(SessionMsg::QueryPosition(QueryPosition::decode_tlv(
                &mut r,
            )?)),
            query_position_rsp::MSG_TYPE => Ok(SessionMsg::QueryPositionRsp(
                QueryPositionRsp::decode_tlv(&mut r)?,
            )),
            query_order::MSG_TYPE => Ok(SessionMsg::QueryOrder(QueryOrder::decode_tlv(&mut r)?)),
            query_order_rsp::MSG_TYPE => Ok(SessionMsg::QueryOrderRsp(QueryOrderRsp::decode_tlv(
                &mut r,
            )?)),
            query_trade::MSG_TYPE => Ok(SessionMsg::QueryTrade(QueryTrade::decode_tlv(&mut r)?)),
            query_trade_rsp::MSG_TYPE => Ok(SessionMsg::QueryTradeRsp(QueryTradeRsp::decode_tlv(
                &mut r,
            )?)),
            t => Err(Error::UnknownMsgType(t)),
        }
    }
}
