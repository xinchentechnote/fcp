//! 性能冒烟（cargo test --release -- --ignored smoke --nocapture）。

use fcp_proto::business::new_order_single::NewOrderSingle;
use fcp_proto::business::trade::Trade;
use fcp_proto::types::*;
use fcp_proto::{encode_fastpath_frame, FastPathDecode};
use flexbin::fastpath::FpReader;
use flexbin::frame::Frame;
use flexbin::limit::Limits;
use flexbin::{Decimal, Timestamp};

#[test]
#[ignore]
fn smoke_perf() {
    let m = NewOrderSingle {
        seq_num: 1,
        cl_ord_id: ClOrdID::new(42),
        order_qty: 100,
        price: Decimal::new(170055, -2),
        security_id: SecurityID::new(600519),
        account_id: AccountID::new(0),
        market: Market::Sse,
        side: Side::Buy,
        ord_type: OrdType::Limit,
        time_in_force: None,
    };
    let mut buf = Vec::with_capacity(96);
    let n = 100_000;
    let t = std::time::Instant::now();
    for _ in 0..n {
        buf.clear();
        encode_fastpath_frame(&m, &mut buf, false);
    }
    let enc = t.elapsed().as_nanos() as f64 / n as f64;

    let lim = Limits::default();
    let frame = Frame::decode(&buf, &lim).unwrap();
    let t = std::time::Instant::now();
    let mut acc = 0u64;
    for _ in 0..n {
        let mut r = FpReader::new(frame.body).unwrap();
        let d = NewOrderSingle::decode_fp(&mut r).unwrap();
        acc += d.cl_ord_id.get();
    }
    let dec = t.elapsed().as_nanos() as f64 / n as f64;
    println!(
        "NewOrderSingle encode={enc:.1}ns decode={dec:.1}ns (acc={acc}, frame={}B)",
        buf.len()
    );

    let tr = Trade {
        seq_num: 1,
        transact_time: Timestamp::from_nanos(1),
        cl_ord_id: ClOrdID::new(1),
        exec_id: ExecID::new(1),
        last_qty: 1,
        cum_qty: 1,
        leaves_qty: 1,
        last_px: Decimal::new(1, 0),
        security_id: SecurityID::new(1),
        market: Market::Sse,
        side: Side::Buy,
        ord_status: OrdStatus::Filled,
    };
    let mut b2 = Vec::with_capacity(128);
    encode_fastpath_frame(&tr, &mut b2, false);
    let f2 = Frame::decode(&b2, &lim).unwrap();
    let t = std::time::Instant::now();
    for _ in 0..n {
        let mut r = FpReader::new(f2.body).unwrap();
        let _ = Trade::decode_fp(&mut r).unwrap();
    }
    let dec2 = t.elapsed().as_nanos() as f64 / n as f64;
    println!("Trade decode={dec2:.1}ns (frame={}B)", b2.len());
}
