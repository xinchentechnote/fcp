//! FCP 协议序列化/反序列化基准（criterion）。
//!
//! 运行：`cargo bench -p fcp-proto --bench proto_bench`，可追加 criterion 参数，如
//! `-- --save-baseline main`。
//!
//! 覆盖三层路径：
//! * `fastpath/*`：业务消息（0x40-0x44）主模式帧编码 + 体解码，全部 5 条消息
//! * `tlv/*`：TLV 模式编码 + 体解码——业务降级（NewOrderSingle）+ 会话消息
//!   （Logon / LogonRsp / QueryPositionRsp / Heartbeat）
//! * `frame_roundtrip/*`：完整接收路径（字节缓冲 → 帧头解析 → 模式分发）
//!
//! 吞吐以帧字节数（Throughput::Bytes）计，criterion 据此同时报告 GB/s。

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use fcp_proto::business::cancel_reject::CancelReject;
use fcp_proto::business::new_order_single::NewOrderSingle;
use fcp_proto::business::order_cancel::OrderCancel;
use fcp_proto::business::order_confirm::OrderConfirm;
use fcp_proto::business::trade::Trade;
use fcp_proto::session::heartbeat::Heartbeat;
use fcp_proto::session::logon::Logon;
use fcp_proto::session::logon_rsp::LogonRsp;
use fcp_proto::session::objects::AccountBinding;
use fcp_proto::session::query_position_rsp::QueryPositionRsp;
use fcp_proto::types::*;
use fcp_proto::{
    decode, encode_fastpath_frame, encode_tlv_frame, FastPathDecode, FastPathEncode, Incoming,
    SessionMsg, TlvDecode,
};
use flexbin::fastpath::FpReader;
use flexbin::frame::Frame;
use flexbin::limit::Limits;
use flexbin::tlv::TlvReader;
use flexbin::{Decimal, Timestamp};

/// 生产帧默认带 CRC-32C（§3.2），基准按真实形态测量。
const WITH_CRC: bool = true;

fn lim() -> Limits {
    Limits::default()
}

// ================================================================ 消息样本

fn new_order_single() -> NewOrderSingle {
    NewOrderSingle {
        seq_num: 1,
        cl_ord_id: ClOrdID::new(999_999_999),
        order_qty: 200,
        price: Decimal::new(170_055, -2),
        security_id: SecurityID::new(600519),
        account_id: AccountID::new(3),
        market: Market::Sse,
        side: Side::Buy,
        ord_type: OrdType::Limit,
        time_in_force: Some(TimeInForce::Day),
    }
}

fn order_cancel() -> OrderCancel {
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

fn order_confirm() -> OrderConfirm {
    OrderConfirm {
        seq_num: 11,
        transact_time: Timestamp::from_nanos(1_758_000_000_000_000_000),
        cl_ord_id: ClOrdID::new(999),
        orig_cl_ord_id: Some(ClOrdID::new(998)),
        order_qty: 200,
        leaves_qty: 100,
        ord_rej_reason: None,
        exec_type: ExecType::OrderConfirm,
        ord_status: OrdStatus::New,
        security_id: SecurityID::new(600519),
        market: Market::Sse,
        side: Side::Buy,
    }
}

fn cancel_reject() -> CancelReject {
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
        last_px: Decimal::new(170_050, -2),
        security_id: SecurityID::new(600519),
        market: Market::Sse,
        side: Side::Buy,
        ord_status: OrdStatus::PartiallyFilled,
    }
}

fn logon() -> Logon<'static> {
    Logon {
        client_id: "sdk-bench-001",
        token: Some(b"0123456789abcdef0123456789abcdef"),
        heart_bt_int: Some(10),
        client_version: Some("fcp-sdk/0.3.0"),
        last_report_seq: 123_456,
    }
}

fn logon_rsp() -> LogonRsp<'static> {
    LogonRsp {
        session_status: SessionStatus::SUCCESS,
        trade_date: 20261014,
        heart_bt_int: 10,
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
    }
}

fn query_position_rsp() -> QueryPositionRsp {
    QueryPositionRsp {
        session_status: 0,
        account_id: 3,
        security_id: 600519,
        market: Market::Sse,
        total_qty: 1000,
        leaves_qty: 400,
        frozen_qty: 200,
        cost_price: Decimal::new(1_700_550, -3),
        market_px: Some(Decimal::new(175_000, -2)),
        pnl: Some(Decimal::new(-1250, -2)),
        is_last: true,
    }
}

fn heartbeat() -> Heartbeat {
    Heartbeat {
        last_recv_seq_num: 999,
    }
}

// ================================================================ 业务 FastPath

/// 业务消息主模式：帧编码 + 体解码（纯序列化开销，不含帧头解析）。
fn bench_fastpath<M>(c: &mut Criterion, name: &str, msg: &M)
where
    M: FastPathEncode + FastPathDecode,
{
    let mut buf = Vec::with_capacity(160);
    encode_fastpath_frame(msg, &mut buf, WITH_CRC);
    let frame_len = buf.len();
    let body = Frame::decode(&buf, &lim()).unwrap().body.to_vec();

    let mut g = c.benchmark_group("fastpath");
    g.throughput(Throughput::Bytes(frame_len as u64));

    g.bench_function(format!("{name}/encode_frame"), |b| {
        b.iter(|| {
            buf.clear();
            encode_fastpath_frame(black_box(msg), &mut buf, WITH_CRC);
        })
    });

    g.bench_function(format!("{name}/decode_body"), |b| {
        b.iter(|| M::decode_fp(&mut FpReader::new(black_box(&body)).unwrap()).unwrap())
    });

    g.finish();
}

// ================================================================ TLV（业务降级 + 会话）

/// TLV 模式：帧编码 + 体解码。业务与会话共用一条路径。
///
/// `$ty` 需给出具体消息类型（借用型消息可省略生命周期参数，
/// 由解码闭包内 TlvReader 的借用推断），用于绑定 `decode_tlv` 的 Self 类型。
macro_rules! bench_tlv {
    ($c:expr, $name:literal, $ty:ty, $msg_type:expr, $make:expr) => {{
        let msg = $make;
        let mut buf = Vec::with_capacity(256);
        encode_tlv_frame($msg_type, &msg, &mut buf, WITH_CRC);
        let frame_len = buf.len();
        let body = Frame::decode(&buf, &lim()).unwrap().body.to_vec();

        // 回环自检（一次性，不在测量路径上）
        {
            let frame = Frame::decode(&buf, &lim()).unwrap();
            let mut r = TlvReader::new(frame.body, &lim());
            let back: $ty = TlvDecode::decode_tlv(&mut r).unwrap();
            assert_eq!(back, msg, "TLV roundtrip 自检失败: {}", $name);
        }

        let mut g = $c.benchmark_group("tlv");
        g.throughput(Throughput::Bytes(frame_len as u64));

        g.bench_function(concat!($name, "/encode_frame"), |b| {
            b.iter(|| {
                buf.clear();
                encode_tlv_frame($msg_type, black_box(&msg), &mut buf, WITH_CRC);
            })
        });

        g.bench_function(concat!($name, "/decode_body"), |b| {
            b.iter(|| {
                let mut r = TlvReader::new(black_box(&body), &lim());
                let d: $ty = TlvDecode::decode_tlv(&mut r).unwrap();
                d
            })
        });

        g.finish();
    }};
}

// ================================================================ 整帧 roundtrip

/// 完整接收路径：字节缓冲 → Frame::decode（帧头/长度/CRC）→ 模式分发。
fn bench_frame_roundtrip(c: &mut Criterion) {
    let mut g = c.benchmark_group("frame_roundtrip");

    let fp = {
        let mut buf = Vec::with_capacity(160);
        encode_fastpath_frame(&new_order_single(), &mut buf, WITH_CRC);
        buf
    };
    g.throughput(Throughput::Bytes(fp.len() as u64));
    g.bench_function("fastpath/new_order_single", |b| {
        b.iter(|| {
            let frame = Frame::decode(black_box(&fp), &lim()).unwrap();
            match decode(&frame, &lim()).unwrap() {
                Incoming::Business(m) => black_box(m),
                Incoming::Session(_) => unreachable!("业务帧"),
            }
        })
    });

    let tlv = {
        let mut buf = Vec::with_capacity(256);
        encode_tlv_frame(
            fcp_proto::business::new_order_single::MSG_TYPE,
            &new_order_single(),
            &mut buf,
            WITH_CRC,
        );
        buf
    };
    g.throughput(Throughput::Bytes(tlv.len() as u64));
    g.bench_function("tlv/new_order_single", |b| {
        b.iter(|| {
            let frame = Frame::decode(black_box(&tlv), &lim()).unwrap();
            match decode(&frame, &lim()).unwrap() {
                Incoming::Business(m) => black_box(m),
                Incoming::Session(_) => unreachable!("业务帧"),
            }
        })
    });

    let session = {
        let mut buf = Vec::with_capacity(256);
        encode_tlv_frame(
            fcp_proto::session::logon_rsp::MSG_TYPE,
            &logon_rsp(),
            &mut buf,
            WITH_CRC,
        );
        buf
    };
    g.throughput(Throughput::Bytes(session.len() as u64));
    g.bench_function("session/logon_rsp", |b| {
        b.iter(|| {
            let frame = Frame::decode(black_box(&session), &lim()).unwrap();
            match decode(&frame, &lim()).unwrap() {
                // 借用解码：提取标量字段作 sink，防止解码被优化掉
                Incoming::Session(SessionMsg::LogonRsp(m)) => black_box((
                    m.session_status,
                    m.trade_date,
                    m.heart_bt_int,
                    m.account_bindings.len(),
                )),
                _ => unreachable!("会话帧"),
            }
        })
    });

    g.finish();
}

fn benches(c: &mut Criterion) {
    bench_fastpath(c, "new_order_single", &new_order_single());
    bench_fastpath(c, "order_cancel", &order_cancel());
    bench_fastpath(c, "order_confirm", &order_confirm());
    bench_fastpath(c, "cancel_reject", &cancel_reject());
    bench_fastpath(c, "trade", &trade());

    // 业务消息 TLV 降级模式（§9.10：协商 EncodeMode=2）
    bench_tlv!(
        c,
        "biz_new_order_single",
        NewOrderSingle,
        fcp_proto::business::new_order_single::MSG_TYPE,
        new_order_single()
    );

    // 会话消息（0x46-0x57，恒为 TLV）
    bench_tlv!(
        c,
        "session_logon",
        Logon,
        fcp_proto::session::logon::MSG_TYPE,
        logon()
    );
    bench_tlv!(
        c,
        "session_logon_rsp",
        LogonRsp,
        fcp_proto::session::logon_rsp::MSG_TYPE,
        logon_rsp()
    );
    bench_tlv!(
        c,
        "session_query_position_rsp",
        QueryPositionRsp,
        fcp_proto::session::query_position_rsp::MSG_TYPE,
        query_position_rsp()
    );
    bench_tlv!(
        c,
        "session_heartbeat",
        Heartbeat,
        fcp_proto::session::heartbeat::MSG_TYPE,
        heartbeat()
    );

    bench_frame_roundtrip(c);
}

criterion_group!(proto_bench, benches);
criterion_main!(proto_bench);
