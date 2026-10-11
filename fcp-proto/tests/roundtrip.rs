//! 全消息 roundtrip（业务双模式）与边界行为测试。

use fcp_proto::business::cancel_reject::CancelReject;
use fcp_proto::business::new_order_single::NewOrderSingle;
use fcp_proto::business::order_cancel::OrderCancel;
use fcp_proto::business::order_confirm::OrderConfirm;
use fcp_proto::business::trade::Trade;
use fcp_proto::types::*;
use fcp_proto::{
    encode_business_tlv_frame, encode_fastpath_frame, FastPathDecode, FbSdkMsg, TlvDecode,
};
use flexbin::fastpath::FpReader;
use flexbin::frame::Frame;
use flexbin::limit::Limits;
use flexbin::tlv::TlvReader;
use flexbin::Decimal;
use flexbin::{Error, Timestamp};

fn lim() -> Limits {
    Limits::default()
}

fn nos() -> NewOrderSingle {
    NewOrderSingle {
        seq_num: 9,
        cl_ord_id: ClOrdID::new(999999999),
        order_qty: 200,
        price: Decimal::new(12345, -3),
        security_id: SecurityID::new(1), // 深市 000001
        account_id: AccountID::new(3),
        market: Market::Szse,
        side: Side::Sell,
        ord_type: OrdType::OpponentBest,
        time_in_force: Some(TimeInForce::Day),
    }
}

fn cancel() -> OrderCancel {
    OrderCancel {
        seq_num: 10,
        cl_ord_id: ClOrdID::new(1000),
        orig_cl_ord_id: ClOrdID::new(999),
        security_id: SecurityID::new(600519),
        account_id: AccountID::new(0),
        market: Market::Sse,
        side: Side::Buy,
    }
}

fn confirm() -> OrderConfirm {
    OrderConfirm {
        seq_num: 11,
        transact_time: Timestamp::from_nanos(1_758_000_000_000_000_000),
        cl_ord_id: ClOrdID::new(999),
        orig_cl_ord_id: Some(ClOrdID::new(998)),
        order_qty: 200,
        leaves_qty: 100,
        ord_rej_reason: Some(0x8001),
        exec_type: ExecType::CancelConfirm,
        ord_status: OrdStatus::PartiallyFilled,
        security_id: SecurityID::new(600519),
        market: Market::Sse,
        side: Side::Buy,
    }
}

fn cxl_rej() -> CancelReject {
    CancelReject {
        seq_num: 12,
        transact_time: Timestamp::from_nanos(42),
        cl_ord_id: ClOrdID::new(1000),
        orig_cl_ord_id: ClOrdID::new(999),
        security_id: SecurityID::new(600519),
        cxl_rej_reason: 0x8002,
        ord_status: OrdStatus::New,
        market: Market::Sse,
    }
}

fn trade() -> Trade {
    Trade {
        seq_num: 13,
        transact_time: Timestamp::from_nanos(43),
        cl_ord_id: ClOrdID::new(999),
        exec_id: ExecID::new(7),
        last_qty: 100,
        cum_qty: 100,
        leaves_qty: 100,
        last_px: Decimal::new(170050, -2),
        security_id: SecurityID::new(600519),
        market: Market::Sse,
        side: Side::Buy,
        ord_status: OrdStatus::PartiallyFilled,
    }
}

/// 业务消息 FastPath 帧编码 → 整帧解码 → 相等，再以 TLV 降级模式回环。
#[test]
fn business_roundtrip_both_modes() {
    let cases: Vec<(&str, FbSdkMsg)> = vec![
        ("NewOrderSingle", FbSdkMsg::NewOrderSingle(nos())),
        ("OrderCancel", FbSdkMsg::OrderCancel(cancel())),
        ("OrderConfirm", FbSdkMsg::OrderConfirm(confirm())),
        ("CancelReject", FbSdkMsg::CancelReject(cxl_rej())),
        ("Trade", FbSdkMsg::Trade(trade())),
    ];
    for (name, msg) in cases {
        // FastPath（默认模式，带 CRC）
        let mut fp = Vec::new();
        match &msg {
            FbSdkMsg::NewOrderSingle(m) => encode_fastpath_frame(m, &mut fp, true),
            FbSdkMsg::OrderCancel(m) => encode_fastpath_frame(m, &mut fp, true),
            FbSdkMsg::OrderConfirm(m) => encode_fastpath_frame(m, &mut fp, true),
            FbSdkMsg::CancelReject(m) => encode_fastpath_frame(m, &mut fp, true),
            FbSdkMsg::Trade(m) => encode_fastpath_frame(m, &mut fp, true),
        }
        let frame = Frame::decode(&fp, &lim()).unwrap();
        assert!(frame.header.flags.crc(), "{name}");
        assert!(frame.header.flags.fastpath(), "{name}");
        assert_eq!(
            FbSdkMsg::decode(&frame, &lim()).unwrap(),
            msg,
            "{name} FastPath"
        );

        // TLV 降级模式
        let mut tlv = Vec::new();
        match &msg {
            FbSdkMsg::NewOrderSingle(m) => encode_business_tlv_frame(m, &mut tlv, false),
            FbSdkMsg::OrderCancel(m) => encode_business_tlv_frame(m, &mut tlv, false),
            FbSdkMsg::OrderConfirm(m) => encode_business_tlv_frame(m, &mut tlv, false),
            FbSdkMsg::CancelReject(m) => encode_business_tlv_frame(m, &mut tlv, false),
            FbSdkMsg::Trade(m) => encode_business_tlv_frame(m, &mut tlv, false),
        }
        let frame = Frame::decode(&tlv, &lim()).unwrap();
        assert!(!frame.header.flags.fastpath(), "{name}");
        assert_eq!(
            FbSdkMsg::decode_tlv(frame.header.msg_type, frame.body, &lim()).unwrap(),
            msg,
            "{name} TLV"
        );
    }
}

/// bitmap 位与 Option 字段一致性：optional 缺席 → 位为 0。
#[test]
fn fastpath_bitmap_optional() {
    let mut buf = Vec::new();
    let m = confirm();
    use fcp_proto::FastPathEncode;
    let mut w = flexbin::fastpath::FpWriter::new(&mut buf);
    m.encode_fp(&mut w);
    w.finish(OrderConfirm::SCHEMA_VERSION);
    let r = FpReader::new(&buf).unwrap();
    assert!(r.bitmap_bit(0) && r.bitmap_bit(1), "两个 optional 均在场");

    let mut m2 = confirm();
    m2.orig_cl_ord_id = None;
    m2.ord_rej_reason = None;
    let mut buf2 = Vec::new();
    let mut w2 = flexbin::fastpath::FpWriter::new(&mut buf2);
    m2.encode_fp(&mut w2);
    w2.finish(OrderConfirm::SCHEMA_VERSION);
    let r2 = FpReader::new(&buf2).unwrap();
    assert!(!r2.bitmap_bit(0) && !r2.bitmap_bit(1));
    let decoded = OrderConfirm::decode_fp(&mut FpReader::new(&buf2).unwrap()).unwrap();
    assert_eq!(decoded, m2);
}

/// TLV 必填缺失 → MissingRequiredField。
#[test]
fn tlv_missing_required() {
    // 仅 Side（tag 6）在场，缺其余必填——按位序报第一个缺失（SeqNum, tag 1）
    let buf = [0x06u8, 0x04, 0x01];
    let mut r = TlvReader::new(&buf, &lim());
    let err = NewOrderSingle::decode_tlv(&mut r).unwrap_err();
    assert!(
        matches!(err, Error::MissingRequiredField(t) if t == 1),
        "got {err:?}"
    );
}

/// TLV 重复 tag → DuplicateTag。
#[test]
fn tlv_duplicate_tag() {
    let mut buf = Vec::new();
    let mut w = flexbin::tlv::TlvWriter::new(&mut buf);
    use fcp_proto::TlvEncode;
    let m = nos();
    m.encode_tlv(&mut w);
    w.u64(2, 42); // 重复 ClOrdID
    let mut r = TlvReader::new(&buf, &lim());
    let err = NewOrderSingle::decode_tlv(&mut r).unwrap_err();
    assert!(matches!(err, Error::DuplicateTag(2)), "got {err:?}");
}

/// FastPath 发送方尾部追加字段：旧读者解码成功、忽略尾字节。
#[test]
fn fastpath_tail_append_tolerated() {
    let mut fp = Vec::new();
    encode_fastpath_frame(&nos(), &mut fp, false);
    let frame = Frame::decode(&fp, &lim()).unwrap();
    let body = frame.body;
    // 模拟新版本追加 8 字节并把 block_length 扩为 56
    let mut extended = body.to_vec();
    extended.extend_from_slice(&[0xAB; 8]);
    extended[0..2].copy_from_slice(&56u16.to_le_bytes());
    let mut r = FpReader::new(&extended).unwrap();
    assert_eq!(NewOrderSingle::decode_fp(&mut r).unwrap(), nos());
}

/// FastPath 发送方为更旧版本（block_length 不足）→ BlockLengthTooSmall。
#[test]
fn fastpath_block_too_small() {
    let mut fp = Vec::new();
    encode_fastpath_frame(&nos(), &mut fp, false);
    let frame = Frame::decode(&fp, &lim()).unwrap();
    let body = frame.body;
    // 截短 block_length 至 16：读第 3 个 u64（offset 16 起）时越界
    let mut old = body.to_vec();
    old[0..2].copy_from_slice(&16u16.to_le_bytes());
    let mut r = FpReader::new(&old).unwrap();
    assert!(matches!(
        NewOrderSingle::decode_fp(&mut r),
        Err(Error::BlockLengthTooSmall { .. })
    ));
}

/// 会话消息 roundtrip（含嵌套对象数组）。
#[test]
fn session_roundtrip() {
    use fcp_proto::session::logon_rsp::{LogonRsp, MSG_TYPE};
    use fcp_proto::session::objects::AccountBinding;
    use fcp_proto::{decode, encode_tlv_frame, Incoming, SessionMsg};

    let m = LogonRsp {
        session_status: SessionStatus::SUCCESS,
        trade_date: 20260919,
        heart_bt_int: 1,
        account_bindings: vec![
            AccountBinding {
                account_id: AccountID::new(1),
                market: Market::Sse,
                account_code: "A123456789",
            },
            AccountBinding {
                account_id: AccountID::new(2),
                market: Market::Szse,
                account_code: "B987654321",
            },
        ],
        text: None,
    };
    let mut out = Vec::new();
    encode_tlv_frame(MSG_TYPE, &m, &mut out, false);
    let frame = Frame::decode(&out, &lim()).unwrap();
    match decode(&frame, &lim()).unwrap() {
        Incoming::Session(SessionMsg::LogonRsp(m2)) => {
            assert_eq!(m2, m);
            assert_eq!(m2.account_bindings.len(), 2);
            assert_eq!(m2.account_bindings[0].account_code, "A123456789");
        }
        other => panic!("{other:?}"),
    }
}
