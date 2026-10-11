//! 业务消息（0x0040-0x0044，FastPath 主模式 + TLV 协商降级模式）。

pub mod cancel_reject;
pub mod new_order_single;
pub mod order_cancel;
pub mod order_confirm;
pub mod trade;

use crate::codec::{check_fastpath_frame, FastPathDecode, TlvDecode};
use cancel_reject::CancelReject;
use flexbin::fastpath::FpReader;
use flexbin::frame::Frame;
use flexbin::limit::Limits;
use flexbin::tlv::TlvReader;
use flexbin::{Error, Result};
use new_order_single::NewOrderSingle;
use order_cancel::OrderCancel;
use order_confirm::OrderConfirm;
use trade::Trade;

/// 业务消息枚举（全 `Copy` 分支，解码零分配）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FbSdkMsg {
    NewOrderSingle(NewOrderSingle),
    OrderCancel(OrderCancel),
    OrderConfirm(OrderConfirm),
    CancelReject(CancelReject),
    Trade(Trade),
}

impl FbSdkMsg {
    /// 从帧解码：按 flags.bit4 选择 FastPath / TLV 路径；校验 schema_id 一致性。
    pub fn decode(frame: &Frame<'_>, limits: &Limits) -> Result<Self> {
        let body = frame.body;
        if frame.header.flags.fastpath() {
            match frame.header.msg_type {
                new_order_single::MSG_TYPE => {
                    check_fastpath_frame(frame, new_order_single::SCHEMA_ID)?;
                    let mut r = FpReader::new(body)?;
                    Ok(FbSdkMsg::NewOrderSingle(NewOrderSingle::decode_fp(&mut r)?))
                }
                order_cancel::MSG_TYPE => {
                    check_fastpath_frame(frame, order_cancel::SCHEMA_ID)?;
                    let mut r = FpReader::new(body)?;
                    Ok(FbSdkMsg::OrderCancel(OrderCancel::decode_fp(&mut r)?))
                }
                order_confirm::MSG_TYPE => {
                    check_fastpath_frame(frame, order_confirm::SCHEMA_ID)?;
                    let mut r = FpReader::new(body)?;
                    Ok(FbSdkMsg::OrderConfirm(OrderConfirm::decode_fp(&mut r)?))
                }
                cancel_reject::MSG_TYPE => {
                    check_fastpath_frame(frame, cancel_reject::SCHEMA_ID)?;
                    let mut r = FpReader::new(body)?;
                    Ok(FbSdkMsg::CancelReject(CancelReject::decode_fp(&mut r)?))
                }
                trade::MSG_TYPE => {
                    check_fastpath_frame(frame, trade::SCHEMA_ID)?;
                    let mut r = FpReader::new(body)?;
                    Ok(FbSdkMsg::Trade(Trade::decode_fp(&mut r)?))
                }
                t => Err(Error::UnknownMsgType(t)),
            }
        } else {
            Self::decode_tlv(frame.header.msg_type, body, limits)
        }
    }

    /// TLV 降级路径解码。
    pub fn decode_tlv(msg_type: u16, body: &[u8], limits: &Limits) -> Result<Self> {
        let mut r = TlvReader::new(body, limits);
        match msg_type {
            new_order_single::MSG_TYPE => Ok(FbSdkMsg::NewOrderSingle(NewOrderSingle::decode_tlv(
                &mut r,
            )?)),
            order_cancel::MSG_TYPE => Ok(FbSdkMsg::OrderCancel(OrderCancel::decode_tlv(&mut r)?)),
            order_confirm::MSG_TYPE => {
                Ok(FbSdkMsg::OrderConfirm(OrderConfirm::decode_tlv(&mut r)?))
            }
            cancel_reject::MSG_TYPE => {
                Ok(FbSdkMsg::CancelReject(CancelReject::decode_tlv(&mut r)?))
            }
            trade::MSG_TYPE => Ok(FbSdkMsg::Trade(Trade::decode_tlv(&mut r)?)),
            t => Err(Error::UnknownMsgType(t)),
        }
    }
}
