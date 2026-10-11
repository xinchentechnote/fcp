//! xtask：开发任务入口。
//!
//! `cargo run -p xtask -- check-fbdl` —— 解析 fbsdk_bin_v0.3.fbdl，与 fcp-proto 手写常量对拍：
//! FieldRegistry ↔ tags::ALL、dispatch ↔ MsgType::ALL、FastPath 布局 ↔ FIELD_SPECS/四常量、
//! TLV 消息与嵌套对象 ↔ TAGS 序列。任一失配即退出码 1（CI 门禁）。

use fcp_proto::business::{cancel_reject, new_order_single, order_cancel, order_confirm, trade};
use fcp_proto::field_spec::FieldSpec;
use fcp_proto::session::{
    heartbeat, logon, logon_rsp, logout, negotiate, objects, reject, report_sync, report_sync_rsp,
};
use fcp_proto::tags;
use fcp_proto::MsgType;
use flexbin::wire::WireType;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("check-fbdl") => check_fbdl(),
        _ => {
            eprintln!("usage: cargo run -p xtask -- check-fbdl");
            std::process::exit(2);
        }
    }
}

// ---------------------------------------------------------------- fbdl 解析

#[derive(Debug, Clone)]
struct RegEntry {
    tag: u16,
    ty: String,
    name: String,
}

#[derive(Debug, Clone)]
enum FieldLine {
    Ref { name: String, bit: Option<u8> },
    Pad(u8),
}

#[derive(Debug)]
struct Packet {
    name: String,
    /// (schema_id, schema_version, block_length)；None = TLV
    fastpath: Option<(u16, u16, u16)>,
    fields: Vec<FieldLine>,
}

struct Fbdl {
    registry: Vec<RegEntry>,
    dispatch: Vec<(u16, String)>,
    packets: Vec<Packet>,
}

fn find_fbdl() -> String {
    for p in [
        "../fbsdk_bin_v0.3.fbdl",
        "fbsdk_bin_v0.3.fbdl",
        "../../fbsdk_bin_v0.3.fbdl",
    ] {
        if let Ok(s) = std::fs::read_to_string(p) {
            return s;
        }
    }
    eprintln!("找不到 fbsdk_bin_v0.3.fbdl（尝试过 ../、./、../../）");
    std::process::exit(2);
}

fn strip_comment(line: &str) -> &str {
    match line.find("//") {
        Some(i) => &line[..i],
        None => line,
    }
}

fn parse_fbdl(src: &str) -> Fbdl {
    let mut fbdl = Fbdl {
        registry: vec![],
        dispatch: vec![],
        packets: vec![],
    };
    let mut mode = ""; // "" | "registry" | "root" | "packet"
    let mut cur: Option<Packet> = None;
    let mut pending_anno: Option<(u16, u16, u16)> = None;

    for raw in src.lines() {
        let stripped = strip_comment(raw).trim().to_string();

        match mode {
            "registry" => {
                if stripped == "}" {
                    mode = "";
                    continue;
                }
                if let Some(rest) = stripped.strip_prefix("@tag(") {
                    let close = rest.find(')').unwrap();
                    let tag: u16 = rest[..close].trim().parse().unwrap();
                    let after = rest[close + 1..].trim();
                    let mut it = after.split_whitespace();
                    let ty = it.next().unwrap().to_string();
                    let name = it.next().unwrap().trim_end_matches(',').to_string();
                    fbdl.registry.push(RegEntry { tag, ty, name });
                }
            }
            "root" => {
                if stripped == "}" {
                    mode = "";
                }
                // dispatch 行：`0x0040 : NewOrderSingle,`
                if let Some((l, r)) = stripped.split_once(':') {
                    let l = l.trim();
                    if let Some(hex) = l.strip_prefix("0x") {
                        if let Ok(id) = u16::from_str_radix(hex, 16) {
                            let name = r.trim().trim_end_matches(',').trim();
                            if !name.is_empty() && !name.contains(' ') {
                                fbdl.dispatch.push((id, name.to_string()));
                            }
                        }
                    }
                }
            }
            "packet" => {
                if stripped == "}" {
                    if let Some(p) = cur.take() {
                        fbdl.packets.push(p);
                    }
                    mode = "";
                    continue;
                }
                let p = cur.as_mut().unwrap();
                if let Some(rest) = stripped.strip_prefix("@optional(bit") {
                    let bit: u8 = rest.split(')').next().and_then(|s| s.parse().ok()).unwrap();
                    // 字段名 = @optional(bitN) 之后的第一个词（反引号文档可能含空格）
                    let name = stripped.split_whitespace().nth(1).unwrap().to_string();
                    p.fields.push(FieldLine::Ref {
                        name,
                        bit: Some(bit),
                    });
                } else if let Some(rest) = stripped.strip_prefix("uint8[") {
                    let n: u8 = rest.split(']').next().and_then(|s| s.parse().ok()).unwrap();
                    p.fields.push(FieldLine::Pad(n));
                } else if !stripped.is_empty() {
                    let name = stripped
                        .split_whitespace()
                        .next()
                        .unwrap()
                        .trim_end_matches(',');
                    if !name.is_empty() {
                        p.fields.push(FieldLine::Ref {
                            name: name.to_string(),
                            bit: None,
                        });
                    }
                }
            }
            _ => {
                if stripped.starts_with("FieldRegistry") {
                    mode = "registry";
                } else if stripped.starts_with("root packet") {
                    mode = "root";
                } else if let Some(rest) = stripped.strip_prefix("@fastpath(") {
                    // @fastpath(schema_id=0x0101, schema_version=1, block_length=48)
                    let mut sid = 0;
                    let mut ver = 0;
                    let mut bl = 0;
                    for kv in rest.trim_end_matches(')').split(',') {
                        let (k, v) = kv.split_once('=').unwrap();
                        match k.trim() {
                            "schema_id" => {
                                sid = u16::from_str_radix(v.trim().trim_start_matches("0x"), 16)
                                    .unwrap()
                            }
                            "schema_version" => ver = v.trim().parse().unwrap(),
                            "block_length" => bl = v.trim().parse().unwrap(),
                            _ => {}
                        }
                    }
                    pending_anno = Some((sid, ver, bl));
                } else if stripped.starts_with("@tlv") {
                    pending_anno = None;
                } else if stripped.starts_with("packet ") || stripped.starts_with("object ") {
                    let name = stripped.split_whitespace().nth(1).unwrap().to_string();
                    cur = Some(Packet {
                        name,
                        fastpath: pending_anno.take(),
                        fields: vec![],
                    });
                    mode = "packet";
                }
            }
        }
    }
    fbdl
}

// ---------------------------------------------------------------- 对拍

fn dsl_wire(ty: &str) -> Option<(WireType, u8)> {
    Some(match ty {
        "uint64" => (WireType::U64, 8),
        "int64" | "quantity" => (WireType::I64, 8),
        "uint32" => (WireType::U32, 4),
        "uint16" => (WireType::U16, 2),
        "uint8" | "bool" => (WireType::U8, 1),
        "price" | "decimal" => (WireType::Decimal, 9),
        "ntime" | "timestamp" => (WireType::Timestamp, 8),
        _ => return None,
    })
}

fn biz_consts(name: &str) -> (&'static [FieldSpec], u16, u16, u16, u16) {
    match name {
        "NewOrderSingle" => (
            new_order_single::FIELD_SPECS,
            new_order_single::MSG_TYPE,
            new_order_single::SCHEMA_ID,
            new_order_single::SCHEMA_VERSION,
            new_order_single::BLOCK_LENGTH,
        ),
        "OrderCancel" => (
            order_cancel::FIELD_SPECS,
            order_cancel::MSG_TYPE,
            order_cancel::SCHEMA_ID,
            order_cancel::SCHEMA_VERSION,
            order_cancel::BLOCK_LENGTH,
        ),
        "OrderConfirm" => (
            order_confirm::FIELD_SPECS,
            order_confirm::MSG_TYPE,
            order_confirm::SCHEMA_ID,
            order_confirm::SCHEMA_VERSION,
            order_confirm::BLOCK_LENGTH,
        ),
        "CancelReject" => (
            cancel_reject::FIELD_SPECS,
            cancel_reject::MSG_TYPE,
            cancel_reject::SCHEMA_ID,
            cancel_reject::SCHEMA_VERSION,
            cancel_reject::BLOCK_LENGTH,
        ),
        "Trade" => (
            trade::FIELD_SPECS,
            trade::MSG_TYPE,
            trade::SCHEMA_ID,
            trade::SCHEMA_VERSION,
            trade::BLOCK_LENGTH,
        ),
        _ => panic!("未知业务消息 {name}"),
    }
}

fn session_tags(name: &str) -> &'static [u16] {
    match name {
        "Logon" => logon::TAGS,
        "LogonRsp" => logon_rsp::TAGS,
        "Logout" => logout::TAGS,
        "Heartbeat" => heartbeat::TAGS,
        "ReportSync" => report_sync::TAGS,
        "ReportSyncRsp" => report_sync_rsp::TAGS,
        "Reject" => reject::TAGS,
        "SchemaNegotiate" => negotiate::TAGS,
        "SchemaNegotiateRsp" => negotiate::TAGS_RSP,
        "QueryAccount" => fcp_proto::session::query_account::TAGS,
        "QueryAccountRsp" => fcp_proto::session::query_account_rsp::TAGS,
        "QueryPosition" => fcp_proto::session::query_position::TAGS,
        "QueryPositionRsp" => fcp_proto::session::query_position_rsp::TAGS,
        "QueryOrder" => fcp_proto::session::query_order::TAGS,
        "QueryOrderRsp" => fcp_proto::session::query_order_rsp::TAGS,
        "QueryTrade" => fcp_proto::session::query_trade::TAGS,
        "QueryTradeRsp" => fcp_proto::session::query_trade_rsp::TAGS,
        "AccountBinding" => objects::ACCOUNT_BINDING_TAGS,
        "SchemaCap" => objects::SCHEMA_CAP_TAGS,
        "NegotResult" => objects::NEGOT_RESULT_TAGS,
        "FieldDef" => objects::FIELD_DEF_TAGS,
        "SchemaDefine" => objects::SCHEMA_DEFINE_TAGS,
        _ => panic!("未知会话消息/对象 {name}"),
    }
}

fn check_fbdl() {
    let src = find_fbdl();
    let fbdl = parse_fbdl(&src);
    let mut failures = 0;

    // 1. FieldRegistry ↔ tags::ALL
    let mut reg: Vec<(u16, &str)> = fbdl
        .registry
        .iter()
        .map(|e| (e.tag, e.name.as_str()))
        .collect();
    reg.sort_by_key(|(t, _)| *t);
    let rust: Vec<(u16, &str)> = tags::ALL.to_vec();
    if reg != rust {
        failures += 1;
        println!("FAIL FieldRegistry ↔ tags::ALL\n  fbdl={reg:?}\n  rust={rust:?}");
    } else {
        println!("PASS FieldRegistry：{} 条 tag/名称一致", reg.len());
    }

    // 2. dispatch ↔ MsgType::ALL
    let mut d: Vec<(u16, &str)> = fbdl
        .dispatch
        .iter()
        .map(|(i, n)| (*i, n.as_str()))
        .collect();
    d.sort_by_key(|(i, _)| *i);
    let r: Vec<(u16, String)> = MsgType::ALL
        .iter()
        .map(|m| (m.id(), format!("{m:?}")))
        .collect();
    let r_refs: Vec<(u16, &str)> = r.iter().map(|(i, n)| (*i, n.as_str())).collect();
    if d != r_refs {
        failures += 1;
        println!("FAIL dispatch ↔ MsgType::ALL\n  fbdl={d:?}\n  rust={r_refs:?}");
    } else {
        println!("PASS dispatch：{} 条 msg_type/名称一致", d.len());
    }

    let tag_of = |name: &str| -> u16 {
        fbdl.registry
            .iter()
            .find(|e| e.name == name)
            .unwrap_or_else(|| panic!("注册表无 {name}"))
            .tag
    };

    // 3. 逐 packet 对拍
    let (mut n_fast, mut n_tlv) = (0, 0);
    for pkt in &fbdl.packets {
        if let Some((sid, ver, bl)) = pkt.fastpath {
            n_fast += 1;
            let (specs, msg_type, schema_id, schema_version, block_length) = biz_consts(&pkt.name);
            let mut expected: Vec<FieldSpec> = vec![];
            let mut off = 0u16;
            for f in &pkt.fields {
                match f {
                    FieldLine::Pad(n) => {
                        expected.push(FieldSpec::pad(off, *n));
                        off += *n as u16;
                    }
                    FieldLine::Ref { name, bit } => {
                        let e = fbdl.registry.iter().find(|e| &e.name == name).unwrap();
                        let (wire, size) =
                            dsl_wire(&e.ty).unwrap_or_else(|| panic!("未知类型 {}", e.ty));
                        expected.push(match bit {
                            Some(b) => FieldSpec::opt(e.tag, wire, off, size, *b),
                            None => FieldSpec::req(e.tag, wire, off, size),
                        });
                        off += size as u16;
                    }
                }
            }
            let mut ok = true;
            if expected != specs.to_vec() {
                println!(
                    "FAIL {} FIELD_SPECS:\n  fbdl={expected:?}\n  rust={specs:?}",
                    pkt.name
                );
                ok = false;
            }
            let dispatch = fbdl
                .dispatch
                .iter()
                .find(|(_, n)| n == &pkt.name)
                .map(|(i, _)| *i);
            if dispatch != Some(msg_type)
                || schema_id != sid
                || schema_version != ver
                || block_length != bl
                || bl != off
            {
                println!(
                    "FAIL {} 常量: rust(msg=0x{msg_type:04X}, sid=0x{schema_id:04X}, ver={schema_version}, bl={block_length}) \
                     fbdl(sid=0x{sid:04X}, ver={ver}, bl={bl}, 计算末偏移={off}, dispatch={dispatch:?})",
                    pkt.name
                );
                ok = false;
            }
            if ok {
                println!("PASS {}（FastPath，block_length={bl}）", pkt.name);
            } else {
                failures += 1;
            }
        } else {
            n_tlv += 1;
            let want: Vec<u16> = pkt
                .fields
                .iter()
                .filter_map(|f| match f {
                    FieldLine::Ref { name, .. } => Some(tag_of(name)),
                    FieldLine::Pad(_) => None,
                })
                .collect();
            let got = session_tags(&pkt.name);
            if want != got.to_vec() {
                failures += 1;
                println!("FAIL {} TAGS:\n  fbdl={want:?}\n  rust={got:?}", pkt.name);
            } else {
                println!("PASS {}（TLV，{} 字段）", pkt.name, want.len());
            }
        }
    }
    println!("共对拍 FastPath 消息 {n_fast} 条、TLV 消息/对象 {n_tlv} 条");
    if failures > 0 {
        println!("check-fbdl：{failures} 项失配");
        std::process::exit(1);
    }
    println!("check-fbdl：全部一致 ✓");
}
