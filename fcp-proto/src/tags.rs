//! 全局 Tag 注册表（counter-sdk-protocol.md §11.1，与 fbsdk_bin_v0.3.fbdl FieldRegistry 对拍锁定）。
//!
//! 规则（FlexBin §13）：tag 永不复用、语义不得变更。
//! 业务 1-21 ｜ 会话 22-37 ｜ 协商 38-56。

/// (tag, 注册名) 汇总——xtask check-fbdl 对拍数据源。
pub const ALL: &[(u16, &str)] = &[
    (1, "SeqNum"),
    (2, "ClOrdID"),
    (3, "OrigClOrdID"),
    (4, "SecurityID"),
    (5, "Market"),
    (6, "Side"),
    (7, "OrdType"),
    (8, "TimeInForce"),
    (9, "AccountID"),
    (10, "Price"),
    (11, "OrderQty"),
    (12, "TransactTime"),
    (13, "ExecType"),
    (14, "OrdStatus"),
    (15, "OrdRejReason"),
    (16, "CxlRejReason"),
    (17, "ExecID"),
    (18, "LastPx"),
    (19, "LastQty"),
    (20, "CumQty"),
    (21, "LeavesQty"),
    (22, "SessionStatus"),
    (23, "HeartBtInt"),
    (24, "Text"),
    (25, "ClientID"),
    (26, "Token"),
    (27, "ClientVersion"),
    (28, "TradeDate"),
    (29, "AccountBindings"),
    (30, "AccountCode"),
    (31, "RefSeqNum"),
    (32, "RefMsgType"),
    (33, "SessionRejectReason"),
    (34, "LastReportSeq"),
    (35, "FromSeqNum"),
    (36, "ToSeqNum"),
    (37, "LastRecvSeqNum"),
    (38, "SchemaCaps"),
    (39, "SchemaId"),
    (40, "VerMax"),
    (41, "VerMin"),
    (42, "WantDefine"),
    (43, "NegotResults"),
    (44, "MsgType"),
    (45, "EncodeMode"),
    (46, "SchemaVer"),
    (47, "SchemaDefines"),
    (48, "BlockLength"),
    (49, "BitmapCap"),
    (50, "Fields"),
    (51, "FieldTag"),
    (52, "FieldTypeId"),
    (53, "FieldOffset"),
    (54, "FieldSize"),
    (55, "FieldPresence"),
    (56, "FieldName"),
    (60, "Available"),
    (61, "Frozen"),
    (62, "TotalEquity"),
    (63, "Currency"),
    (64, "IsLast"),
    (65, "TotalQty"),
    (66, "FrozenQty"),
    (67, "CostPrice"),
    (68, "MarketPx"),
    (69, "PnL"),
];

pub const SEQ_NUM: u16 = 1;
pub const CL_ORD_ID: u16 = 2;
pub const ORIG_CL_ORD_ID: u16 = 3;
pub const SECURITY_ID: u16 = 4;
pub const MARKET: u16 = 5;
pub const SIDE: u16 = 6;
pub const ORD_TYPE: u16 = 7;
pub const TIME_IN_FORCE: u16 = 8;
pub const ACCOUNT_ID: u16 = 9;
pub const PRICE: u16 = 10;
pub const ORDER_QTY: u16 = 11;
pub const TRANSACT_TIME: u16 = 12;
pub const EXEC_TYPE: u16 = 13;
pub const ORD_STATUS: u16 = 14;
pub const ORD_REJ_REASON: u16 = 15;
pub const CXL_REJ_REASON: u16 = 16;
pub const EXEC_ID: u16 = 17;
pub const LAST_PX: u16 = 18;
pub const LAST_QTY: u16 = 19;
pub const CUM_QTY: u16 = 20;
pub const LEAVES_QTY: u16 = 21;
pub const SESSION_STATUS: u16 = 22;
pub const HEART_BT_INT: u16 = 23;
pub const TEXT: u16 = 24;
pub const CLIENT_ID: u16 = 25;
pub const TOKEN: u16 = 26;
pub const CLIENT_VERSION: u16 = 27;
pub const TRADE_DATE: u16 = 28;
pub const ACCOUNT_BINDINGS: u16 = 29;
pub const ACCOUNT_CODE: u16 = 30;
pub const REF_SEQ_NUM: u16 = 31;
pub const REF_MSG_TYPE: u16 = 32;
pub const SESSION_REJECT_REASON: u16 = 33;
pub const LAST_REPORT_SEQ: u16 = 34;
pub const FROM_SEQ_NUM: u16 = 35;
pub const TO_SEQ_NUM: u16 = 36;
pub const LAST_RECV_SEQ_NUM: u16 = 37;
pub const SCHEMA_CAPS: u16 = 38;
pub const SCHEMA_ID: u16 = 39;
pub const VER_MAX: u16 = 40;
pub const VER_MIN: u16 = 41;
pub const WANT_DEFINE: u16 = 42;
pub const NEGOT_RESULTS: u16 = 43;
pub const MSG_TYPE: u16 = 44;
pub const ENCODE_MODE: u16 = 45;
pub const SCHEMA_VER: u16 = 46;
pub const SCHEMA_DEFINES: u16 = 47;
pub const BLOCK_LENGTH: u16 = 48;
pub const BITMAP_CAP: u16 = 49;
pub const FIELDS: u16 = 50;
pub const FIELD_TAG: u16 = 51;
pub const FIELD_TYPE_ID: u16 = 52;
pub const FIELD_OFFSET: u16 = 53;
pub const FIELD_SIZE: u16 = 54;
pub const FIELD_PRESENCE: u16 = 55;
pub const FIELD_NAME: u16 = 56;

// 查询消息字段（Tag 60-69，M4a）
pub const AVAILABLE: u16 = 60;
pub const FROZEN: u16 = 61;
pub const TOTAL_EQUITY: u16 = 62;
pub const CURRENCY: u16 = 63;
pub const IS_LAST: u16 = 64;
pub const TOTAL_QTY: u16 = 65;
pub const FROZEN_QTY: u16 = 66;
pub const COST_PRICE: u16 = 67;
pub const MARKET_PX: u16 = 68;
pub const PNL: u16 = 69;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_tags_unique_and_contiguous() {
        // 编译期唯一性由常量名保证；此处校验汇总表 1-56 连续无重复
        let mut seen: Vec<u16> = ALL.iter().map(|(t, _)| *t).collect();
        seen.sort_unstable();
        assert_eq!(
            seen,
            (1..=69)
                .filter(|t| !matches!(t, 57..=59))
                .collect::<Vec<u16>>()
        );
        let mut names: Vec<&str> = ALL.iter().map(|(_, n)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 66, "注册名不得重复");
    }
}
