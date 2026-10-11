//! 语义 newtype 与枚举（counter-sdk-protocol.md §4）。
//!
//! 枚举解码保留未知原始值（`Other`）——前向兼容：新版对端新增枚举值不致解码失败。

use core::fmt;

// ---------------------------------------------------------------- newtype

macro_rules! newtype {
    ($name:ident, $ty:ty, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
        pub struct $name(pub $ty);

        impl $name {
            #[inline]
            pub const fn new(v: $ty) -> Self {
                $name(v)
            }
            #[inline]
            pub const fn get(self) -> $ty {
                self.0
            }
        }

        impl From<$ty> for $name {
            #[inline]
            fn from(v: $ty) -> Self {
                $name(v)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

newtype!(
    ClOrdID,
    u64,
    "SDK 订单号，当日唯一，<= 9,999,999,999（直映交易所 char[10] 数字串）"
);
newtype!(
    SecurityID,
    u32,
    "证券代码（6 位代码整数值，柜台负责与两市字符格式互转）"
);
newtype!(
    AccountID,
    u32,
    "柜台账户映射 ID，0 = 会话主账户（登录时建立映射）"
);
newtype!(
    ExecID,
    u64,
    "柜台成交编号，当日唯一（成交去重依据；与交易所编号映射由柜台留存）"
);

// ---------------------------------------------------------------- 枚举

/// 未知原始值包装。`from_raw` 永不失败：已知值映射具名变体，其余进 `Other`。
macro_rules! raw_enum {
    ($name:ident, $ty:ty, { $($variant:ident = $val:literal),+ $(,)? } , $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant,)+
            /// 未知原始值（前向兼容保留）
            Other($ty),
        }

        impl $name {
            pub const fn from_raw(v: $ty) -> Self {
                match v {
                    $($val => $name::$variant,)+
                    _ => $name::Other(v),
                }
            }
            pub const fn raw(self) -> $ty {
                match self {
                    $($name::$variant => $val,)+
                    $name::Other(v) => v,
                }
            }
            pub const fn is_known(self) -> bool {
                !matches!(self, $name::Other(_))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $($name::$variant => write!(f, stringify!($variant)),)+
                    $name::Other(v) => write!(f, "Other(0x{v:X})"),
                }
            }
        }
    };
}

raw_enum!(Market, u8, { Sse = 1, Szse = 2 }, "市场：1=上交所 2=深交所（§4.1）");
raw_enum!(Side, u8, { Buy = 1, Sell = 2 }, "买卖方向：1=买 2=卖（两市一致）");
raw_enum!(
    OrdType,
    u8,
    {
        Limit = 1,              // 限价
        OpponentBest = 2,       // 对手方最优
        SelfBest = 3,           // 本方最优
        BestFiveThenLimit = 4,  // 最优五档即时成交剩余转限价（市转限）
        ImmediateOrCancel = 5,  // 即时成交剩余撤销（市转撤）
    },
    "订单类型（FB-SDK 统一枚举，柜台映射两市取值，§4.2）"
);
raw_enum!(
    TimeInForce,
    u8,
    { Day = 0 },
    "订单有效时间：0=当日有效（v0.3 仅此值）"
);
raw_enum!(
    ExecType,
    u8,
    { OrderConfirm = 0, CancelConfirm = 4, OrderReject = 8 },
    "执行类型（OrderConfirm 专用，取值对齐两市 0/4/8）"
);
raw_enum!(
    OrdStatus,
    u8,
    { New = 0, PartiallyFilled = 1, Filled = 2, Cancelled = 4, Rejected = 8 },
    "订单状态（深市超集 0/1/2/4/8，沪市仅产生 0/4/8）"
);
raw_enum!(EncodeMode, u8, { FastPath = 1, Tlv = 2, Disabled = 3 }, "Schema 协商结果（§9.10）");

/// 会话状态码（u16；LogonRsp/Logout/ReportSyncRsp 共用，取值随消息语境，§9.2-§9.6）。
///
/// 采用 newtype 而非枚举：LogonRsp 与 Logout 的取值域在 0/4 上语义不同，按消息语境解释。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct SessionStatus(pub u16);

impl SessionStatus {
    // LogonRsp
    pub const SUCCESS: SessionStatus = SessionStatus(0);
    pub const AUTH_FAILED: SessionStatus = SessionStatus(1);
    pub const VERSION_INCOMPATIBLE: SessionStatus = SessionStatus(2);
    pub const TRADE_DATE_MISMATCH: SessionStatus = SessionStatus(3);
    pub const DUPLICATE_LOGON: SessionStatus = SessionStatus(4);
    pub const RETENTION_INSUFFICIENT: SessionStatus = SessionStatus(5);
    // Logout（0/4 与 LogonRsp 语义不同，按消息语境）
    pub const USER_LOGOUT: SessionStatus = SessionStatus(0);
    pub const HEARTBEAT_TIMEOUT: SessionStatus = SessionStatus(1);
    pub const PROTOCOL_ERROR: SessionStatus = SessionStatus(2);
    pub const SERVER_CLOSING: SessionStatus = SessionStatus(3);
    pub const DAY_ROLL: SessionStatus = SessionStatus(4);

    #[inline]
    pub const fn new(v: u16) -> Self {
        SessionStatus(v)
    }
}

impl fmt::Display for SessionStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// 会话级拒绝原因（Reject 消息，§9.8）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct SessionRejectReason(pub u16);

impl SessionRejectReason {
    pub const UNKNOWN_MSG_TYPE: SessionRejectReason = SessionRejectReason(1);
    pub const SCHEMA_MISMATCH: SessionRejectReason = SessionRejectReason(2);
    pub const BODY_TOO_LARGE: SessionRejectReason = SessionRejectReason(3);
    pub const DECODE_FAILED: SessionRejectReason = SessionRejectReason(4);
    pub const NOT_LOGGED_IN: SessionRejectReason = SessionRejectReason(5);
    pub const NOT_READY: SessionRejectReason = SessionRejectReason(6);

    #[inline]
    pub const fn new(v: u16) -> Self {
        SessionRejectReason(v)
    }
}

impl fmt::Display for SessionRejectReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_keep_unknown_raw() {
        assert_eq!(Market::from_raw(1), Market::Sse);
        assert_eq!(Market::from_raw(9), Market::Other(9));
        assert_eq!(Market::Other(9).raw(), 9);
        assert!(!Market::Other(9).is_known());
        assert_eq!(OrdStatus::from_raw(2), OrdStatus::Filled);
        assert_eq!(OrdStatus::from_raw(7), OrdStatus::Other(7));
        assert_eq!(ExecType::from_raw(4).raw(), 4);
    }

    #[test]
    fn newtype_ergonomics() {
        let id: SecurityID = 600519.into();
        assert_eq!(id.get(), 600519);
        assert_eq!(ClOrdID::new(42), 42u64.into());
    }
}
