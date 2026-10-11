//! M4a 查询消息 roundtrip 测试。

use fcp_proto::session::query_account::QueryAccount;
use fcp_proto::session::query_account_rsp::QueryAccountRsp;
use fcp_proto::session::query_order::QueryOrder;
use fcp_proto::session::query_order_rsp::QueryOrderRsp;
use fcp_proto::session::query_position::QueryPosition;
use fcp_proto::session::query_position_rsp::QueryPositionRsp;
use fcp_proto::session::query_trade::QueryTrade;
use fcp_proto::session::query_trade_rsp::QueryTradeRsp;
use fcp_proto::types::*;
use fcp_proto::{decode, encode_tlv_frame, Incoming, SessionMsg, TlvEncode};
use flexbin::frame::Frame;
use flexbin::limit::Limits;
use flexbin::Decimal;

fn assert_session<F>(msg_type: u16, msg: &impl TlvEncode, f: F)
where
    F: FnOnce(&SessionMsg),
{
    let mut out = Vec::new();
    encode_tlv_frame(msg_type, msg, &mut out, false);
    let lim = Limits::default();
    let frame = Frame::decode(&out, &lim).unwrap();
    match decode(&frame, &lim).unwrap() {
        Incoming::Session(s) => f(&s),
        other => panic!("{other:?}"),
    }
}

#[test]
fn qa() {
    let m = QueryAccount { account_id: 0 };
    assert_session(0x0050, &m, |s| {
        if let SessionMsg::QueryAccount(m2) = s {
            assert_eq!(*m2, m);
        } else {
            panic!()
        }
    });
}

#[test]
fn qa_rsp() {
    let m = QueryAccountRsp {
        session_status: 0,
        account_id: 1,
        market: Market::Sse,
        available: Decimal::new(1000000, -2),
        frozen: Decimal::new(50000, -2),
        total_equity: Decimal::new(1050000, -2),
        currency: Some("CNY"),
        is_last: true,
        text: None,
    };
    assert_session(0x0051, &m, |s| {
        if let SessionMsg::QueryAccountRsp(m2) = s {
            assert_eq!(m2.available, m.available);
            assert_eq!(m2.frozen, m.frozen);
            assert_eq!(m2.total_equity, m.total_equity);
            assert!(m2.is_last);
        } else {
            panic!()
        }
    });
}

#[test]
fn qp() {
    let m = QueryPosition {
        account_id: 0,
        security_id: 600519,
    };
    assert_session(0x0052, &m, |s| {
        if let SessionMsg::QueryPosition(m2) = s {
            assert_eq!(m2.security_id, 600519);
        } else {
            panic!()
        }
    });
}

#[test]
fn qp_rsp() {
    let m = QueryPositionRsp {
        session_status: 0,
        account_id: 1,
        security_id: 600519,
        market: Market::Sse,
        total_qty: 10000,
        leaves_qty: 8000,
        frozen_qty: 2000,
        cost_price: Decimal::new(170000, -2),
        market_px: Some(Decimal::new(175000, -2)),
        pnl: Some(Decimal::new(500000, -2)),
        is_last: true,
    };
    assert_session(0x0053, &m, |s| {
        if let SessionMsg::QueryPositionRsp(m2) = s {
            assert_eq!(m2.total_qty, 10000);
            assert_eq!(m2.cost_price, m.cost_price);
            assert!(m2.is_last);
        } else {
            panic!()
        }
    });
}

#[test]
fn qo() {
    let m = QueryOrder { cl_ord_id: 42 };
    assert_session(0x0054, &m, |s| {
        if let SessionMsg::QueryOrder(m2) = s {
            assert_eq!(m2.cl_ord_id, 42);
        } else {
            panic!()
        }
    });
}

#[test]
fn qo_rsp() {
    let m = QueryOrderRsp {
        session_status: 0,
        cl_ord_id: 42,
        security_id: 600519,
        market: Market::Sse,
        side: Side::Buy,
        ord_status: OrdStatus::PartiallyFilled,
        price: Decimal::new(170055, -2),
        order_qty: 10000,
        cum_qty: 4000,
        leaves_qty: 6000,
        transact_time: flexbin::Timestamp(123),
        is_last: false,
    };
    assert_session(0x0055, &m, |s| {
        if let SessionMsg::QueryOrderRsp(m2) = s {
            assert_eq!(m2.ord_status, OrdStatus::PartiallyFilled);
            assert_eq!(m2.cum_qty, 4000);
            assert!(!m2.is_last);
        } else {
            panic!()
        }
    });
}

#[test]
fn qt() {
    let m = QueryTrade {
        cl_ord_id: 0,
        exec_id: 0,
    };
    assert_session(0x0056, &m, |s| {
        if let SessionMsg::QueryTrade(m2) = s {
            assert_eq!(m2.exec_id, 0);
        } else {
            panic!()
        }
    });
}

#[test]
fn qt_rsp() {
    let m = QueryTradeRsp {
        session_status: 0,
        cl_ord_id: 42,
        exec_id: 7,
        security_id: 600519,
        market: Market::Sse,
        side: Side::Buy,
        last_px: Decimal::new(170050, -2),
        last_qty: 4000,
        transact_time: flexbin::Timestamp(456),
        is_last: true,
    };
    assert_session(0x0057, &m, |s| {
        if let SessionMsg::QueryTradeRsp(m2) = s {
            assert_eq!(m2.last_px, m.last_px);
            assert_eq!(m2.last_qty, 4000);
            assert!(m2.is_last);
        } else {
            panic!()
        }
    });
}
