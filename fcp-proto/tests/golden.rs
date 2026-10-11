//! 规范示例帧 golden bytes 测试（counter-sdk-protocol.md §8 / §9.9 / §9.10.3）。
//!
//! 三条帧字节均已在协议文档侧逐字段核验——实现与规范的硬绑定。

use fcp_proto::business::new_order_single::NewOrderSingle;
use fcp_proto::session::logon::Logon;
use fcp_proto::session::negotiate::SchemaNegotiate;
use fcp_proto::session::objects::SchemaCap;
use fcp_proto::types::*;
use fcp_proto::{decode, encode_fastpath_frame, encode_tlv_frame, Incoming};
use flexbin::frame::Frame;
use flexbin::limit::Limits;
use flexbin::Decimal;

fn hex(s: &str) -> Vec<u8> {
    let clean: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    assert_eq!(clean.len() % 2, 0);
    (0..clean.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&clean[i..i + 2], 16).unwrap())
        .collect()
}

fn assert_hex_eq(got: &[u8], want: &[u8]) {
    assert_eq!(
        got,
        want,
        "帧字节不符:\n  got  = {}\n  want = {}",
        got.iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" "),
        want.iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
}

/// §8 示例：买 600519，10000 股 @ 1700.55，限价，会话主账户；SeqNum=1，ClOrdID=100000001。
#[test]
fn golden_new_order_single() {
    let m = NewOrderSingle {
        seq_num: 1,
        cl_ord_id: ClOrdID::new(100000001),
        order_qty: 10000,
        price: Decimal::new(170055, -2),
        security_id: SecurityID::new(600519),
        account_id: AccountID::new(0),
        market: Market::Sse,
        side: Side::Buy,
        ord_type: OrdType::Limit,
        time_in_force: None,
    };

    let golden = hex("E5F1 0100 4000 3A000000 1200     \
         8102                             \
         3000 0100 00000000               \
         0100000000000000                 \
         01E1F50500000000                 \
         1027000000000000                 \
         4798020000000000FE               \
         000000                           \
         C7290900                         \
         00000000                         \
         0101 0100");
    assert_eq!(golden.len(), 70, "文档声称 70 字节");

    let mut out = Vec::new();
    encode_fastpath_frame(&m, &mut out, false);
    assert_hex_eq(&out, &golden);

    // 解码回环
    let lim = Limits::default();
    let frame = Frame::decode(&out, &lim).unwrap();
    assert_eq!(frame.schema_id, Some(0x0101));
    match decode(&frame, &lim).unwrap() {
        Incoming::Business(fcp_proto::FbSdkMsg::NewOrderSingle(m2)) => {
            assert_eq!(m2, m);
            assert_eq!(m2.price.to_string(), "1700.55");
            assert_eq!(m2.security_id.get(), 600519);
        }
        other => panic!("解码结果不符: {other:?}"),
    }

    // 带 CRC 帧同样回环（篡改一字节必须 CrcMismatch）
    let mut with_crc = Vec::new();
    encode_fastpath_frame(&m, &mut with_crc, true);
    assert_eq!(with_crc.len(), 74);
    Frame::decode(&with_crc, &lim).unwrap();
    let mut bad = with_crc.clone();
    bad[13] ^= 0xFF;
    assert!(matches!(
        Frame::decode(&bad, &lim),
        Err(flexbin::Error::CrcMismatch { .. })
    ));
}

/// §9.9 示例：ClientID="alpha-1"，HeartBtInt=1s，LastReportSeq=0（新会话，无 Token）。
#[test]
fn golden_logon() {
    let m = Logon {
        client_id: "alpha-1",
        token: None,
        heart_bt_int: Some(1),
        client_version: None,
        last_report_seq: 0,
    };

    let golden = hex("E5F1 0100 4600 18000000 0000     \
         1981 07 616C7068612D31          \
         1706 0100                        \
         220A 0000000000000000");
    assert_eq!(golden.len(), 36, "文档声称 36 字节");

    let mut out = Vec::new();
    encode_tlv_frame(0x0046, &m, &mut out, false);
    assert_hex_eq(&out, &golden);

    let lim = Limits::default();
    let frame = Frame::decode(&out, &lim).unwrap();
    match decode(&frame, &lim).unwrap() {
        Incoming::Session(fcp_proto::SessionMsg::Logon(m2)) => {
            assert_eq!(m2, m);
            assert_eq!(m2.client_id, "alpha-1");
            assert_eq!(m2.heart_bt_int, Some(1));
        }
        other => panic!("解码结果不符: {other:?}"),
    }
}

/// §9.10.3 示例：SchemaCaps = [(0x0101,1,1),(0x0102,1,1)]，WantDefine=TRUE。
#[test]
fn golden_schema_negotiate() {
    let m = SchemaNegotiate {
        schema_caps: vec![
            SchemaCap {
                schema_id: 0x0101,
                ver_max: 1,
                ver_min: 1,
            },
            SchemaCap {
                schema_id: 0x0102,
                ver_max: 1,
                ver_min: 1,
            },
        ],
        want_define: Some(true),
    };

    let golden = hex("E5F1 0100 4D00 22000000 0000     \
         26841C                           \
         8302                             \
         0C 2706 0101 2806 0100 2906 0100 \
         0C 2706 0201 2806 0100 2906 0100 \
         2A0101");
    assert_eq!(golden.len(), 46, "文档声称 46 字节");

    let mut out = Vec::new();
    encode_tlv_frame(0x004D, &m, &mut out, false);
    assert_hex_eq(&out, &golden);

    let lim = Limits::default();
    let frame = Frame::decode(&out, &lim).unwrap();
    match decode(&frame, &lim).unwrap() {
        Incoming::Session(fcp_proto::SessionMsg::SchemaNegotiate(m2)) => {
            assert_eq!(m2, m);
            assert_eq!(m2.schema_caps.len(), 2);
            assert_eq!(m2.schema_caps[1].schema_id, 0x0102);
            assert_eq!(m2.want_define, Some(true));
        }
        other => panic!("解码结果不符: {other:?}"),
    }
}
