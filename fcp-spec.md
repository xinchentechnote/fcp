# FCP：基于 FlexBin 的柜台交易协议
## FCP Protocol Specification v0.3-draft（FlexBin Counter Protocol）

> FlexBin Counter Protocol —— 柜台 / Trader SDK 间证券交易接口
>
> 命名说明：本协议原名「FB-SDK 协议」，现更名 **FCP**；FB-SDK 一词保留给基于本协议的
> 客户端 SDK（fbsdk-rt / fbsdk-ffi，CTP-like Api/Spi）。工程资产（fbsdk-proto crate、
> fbsdk_bin_v0.3.fbdl）的改名待下一版本统一执行，本文先行统一文档口径。

底层编码遵循 [design.md](design.md)（FlexBin v1.0-draft2）。

---

## 1. 定位与范围

FCP 是券商极速柜台（Counter）与其 Trader SDK 之间的内部交易协议：

```
+-----------+  FB-SDK   +----------+  SSE Bin /  +------------+
| 策略/SDK  | <-------> |  极速柜台 |  SZSE Bin   | 沪深交易所   |
+-----------+  (本协议)  +----------+ <--------> +------------+
```

* **统一市场视图**：SDK 只见一套消息与枚举；沪深两市协议差异（PBU/ApplID/时间格式/价格定点/信用标签等）全部在柜台终结
* **覆盖范围（v0.3）**：沪深现货集中竞价（A 股）主链路——5 条业务消息（委托、撤单、确认、撤单失败、成交）+ 9 条会话管理消息（登录及应答、注销、心跳、回报补发及应答、会话拒绝、Schema 协商及应答）
* **未覆盖（后续版本）**：信用交易、大宗/盘后/固收/衍生品业务、查询/对账类消息

---

## 2. 设计原则

1. **热路径全 FastPath**：5 条业务消息全部使用 FlexBin FastPath 固定布局，偏移编译期预计算，零反射、零分支解析
2. **全数值化标识**：FastPath（依 FlexBin v1.0-draft2）只允许定长字段，因此一切标识数值化——
   * ClOrdID：U64，SDK 生成，当日会话唯一；交易所报文为 char[10] 数字串，故约束 `1 <= ClOrdID <= 9,999,999,999`（约 2^33），建议高位做策略分片、低位自增
   * SecurityID：U32，6 位证券代码的整数值（如 600519）；柜台负责与两市 char[8]/char[12] 格式互转
   * AccountID：U32，柜台账户映射 ID，登录时建立 `AccountID <-> 股东代码(分市场)` 映射；0 = 会话主账户
3. **会话配置下沉**：PBU、BizID、BranchID、ClearingFirm、SecurityIDSource、OwnerType、UserInfo 等两市必填但会话内不变的一切字段，由柜台在组包时从会话配置注入，不占用 SDK 线上报文
4. **统一枚举 + 柜台映射**：FCP 定义自己的枚举值域，柜台维护到两市取值的映射（见第 4 节）
5. **精确十进制**：价格使用 FlexBin DECIMAL（i64 mantissa + i8 scale），语义无损；柜台负责换算为两市定点格式（沪 price int64、深 N13(4)）
6. **时间统一**：全部使用 FlexBin TIMESTAMP（I64，UTC 纳秒纪元，见 design.md §9.6）；柜台负责与两市时间字段格式互转

---

## 3. 通道与消息总览

| 通道 | 方向 | 序号字段 |
| ---- | ---- | ---- |
| 请求通道 | SDK → 柜台 | SeqNum：U64，从 1 单调递增，重连不回退 |
| 回报通道 | 柜台 → SDK | SeqNum：U64，从 1 连续递增（对齐两市 ReportIndex 语义，用于缺口检测与补发） |

两通道可为同一 TCP 连接的双工方向，也可物理分离；序号空间彼此独立。

### 3.1 msg_type / schema_id 分配

| msg_type | 消息 | 方向 | schema_id | schema_version |
| -------- | ---- | ---- | --------- | -------------- |
| 0x0040 | NewOrderSingle 委托申报 | SDK → 柜台 | 0x0101 | 1 |
| 0x0041 | OrderCancel 撤单申报 | SDK → 柜台 | 0x0102 | 1 |
| 0x0042 | OrderConfirm 确认 | 柜台 → SDK | 0x0103 | 1 |
| 0x0043 | CancelReject 撤单失败 | 柜台 → SDK | 0x0104 | 1 |
| 0x0044 | Trade 成交回报 | 柜台 → SDK | 0x0105 | 1 |
| 0x0045 | OrderReject 委托拒绝（独立消息，预留） | 柜台 → SDK | - | - |
| 0x0046 | Logon 登录 | SDK → 柜台 | - | - |
| 0x0047 | LogonRsp 登录应答 | 柜台 → SDK | - | - |
| 0x0048 | Logout 注销 | 双向 | - | - |
| 0x0049 | Heartbeat 心跳 | 双向 | - | - |
| 0x004A | ReportSync 回报补发请求 | SDK → 柜台 | - | - |
| 0x004B | ReportSyncRsp 补发应答 | 柜台 → SDK | - | - |
| 0x004C | Reject 会话级拒绝 | 双向 | - | - |
| 0x004D | SchemaNegotiate Schema 协商请求 | SDK → 柜台 | - | - |
| 0x004E | SchemaNegotiateRsp 协商应答 | 柜台 → SDK | - | - |
| 0x0050 | QueryAccount 资金查询 | SDK → 柜台 | - | - |
| 0x0051 | QueryAccountRsp 资金查询应答 | 柜台 → SDK | - | - |
| 0x0052 | QueryPosition 持仓查询 | SDK → 柜台 | - | - |
| 0x0053 | QueryPositionRsp 持仓查询应答 | 柜台 → SDK | - | - |
| 0x0054 | QueryOrder 当日委托查询 | SDK → 柜台 | - | - |
| 0x0055 | QueryOrderRsp 委托查询应答 | 柜台 → SDK | - | - |
| 0x0056 | QueryTrade 当日成交查询 | SDK → 柜台 | - | - |
| 0x0057 | QueryTradeRsp 成交查询应答 | 柜台 → SDK | - | - |

> 确认消息（0x0042）以 ExecType 复用承载"委托确认 / 委托拒绝 / 撤单确认"三种语义，与两市 Confirm/ExecutionConfirm 的 ExecType 0/4/8 取值对齐；"撤单失败"独立为 CancelReject，对应两市 CancelReject 报文。

### 3.2 帧结构约定

* 业务消息（0x0040-0x0044）默认使用 FastPath（flags.bit4=1）并携带 schema_id（flags.bit1=1）；协商结果无公共 Schema 版本时按 9.10 降级 TLV（依 §5 字段表的 Tag/Type 编码）
* 会话消息（0x0046-0x0057）采用 TLV 模式（flags.bit4=0），不携带 schema_id——低频、含变长字段，无需固定布局
* FCP 每条消息 schema 固定声明 32 个 optional 槽位，presence bitmap 恒为 4 字节，所有消息体结构统一为：

```
u16 block_length    // bitmap + 字段区 + 填充（8 字节对齐取整）
u16 schema_version
u8[4] presence bitmap
<字段区：偏移见各消息定义，缺失的 optional 字段保留字节填 0>
```

* bitmap 容量（4 字节）冻结；后续演进只能尾部追加字段 / 启用保留 bitmap 位（FlexBin §11.3 / §11.5）
* CRC（flags.bit3）默认**开启**（CRC-32C 硬件指令开销约数十 ns）；同城机房间链路可协商关闭

---

## 4. 公共定义

### 4.1 枚举

| 枚举 | 取值 |
| ---- | ---- |
| Market | 1 = 上交所，2 = 深交所 |
| Side | 1 = 买，2 = 卖（两市一致） |
| OrdType | 1 = 限价，2 = 对手方最优，3 = 本方最优，4 = 最优五档即时成交剩余转限价（市转限），5 = 即时成交剩余撤销（市转撤） |
| TimeInForce | 0 = 当日有效（v0.1 仅此值） |
| ExecType（仅 OrderConfirm） | 0 = 委托确认，4 = 撤单确认，8 = 委托拒绝 |
| OrdStatus | 0 = 新订单，1 = 部分成交，2 = 全部成交，4 = 已撤销，8 = 已拒绝（深市超集，沪市仅产生 0/4/8） |

### 4.2 OrdType 到两市订单类型映射（柜台执行）

| FB-SDK | 含义 | 上交所 OrdType | 深交所 OrdType |
| ------ | ---- | -------------- | -------------- |
| 1 | 限价 | 2 | 2 |
| 2 | 对手方最优 | 5 | 市价类（经 StopPx/MinQty/MaxPriceLevels/TimeInForce 组合表达，映射表见附录，待核） |
| 3 | 本方最优 | 4 | U |
| 4 | 市转限 | 3 | 市价类（同上，待核） |
| 5 | 市转撤 | 1 | 市价类（同上，待核） |

### 4.3 拒绝码（U16）分段

| 区间 | 含义 |
| ---- | ---- |
| 0x0000 | 成功 |
| 0x0001 - 0x0FFF | 柜台本地拒绝（示例：0x0001 风控拒绝，0x0002 资金/额度不足，0x0003 权限不足，0x0004 非法参数，0x0005 ClOrdID 重复） |
| 0x1000 - 0x7FFF | 柜台转换/内部错误 |
| 0x8000 - 0x7FFF... | 交易所原始拒绝码透传（完整映射表见附录，待定义） |

### 4.4 标识与格式转换（柜台执行）

| FCP | 上交所 | 深交所 |
| ------ | ------ | ------ |
| ClOrdID U64（<= 9,999,999,999） | char[10] 十进制串 | char[10] 十进制串 |
| SecurityID U32 | char[12]（前 6 位有效） | char[8] |
| AccountID U32（映射） | char[13] Account（前 10 位有效） | char[12] AccountID |
| Price DECIMAL | int64 price（定点换算） | N13(4) 定点 |
| OrderQty I64（股） | int64 quantity | N15(2) |
| TIMESTAMP（UTC 纳秒） | ntime | LocalTimestamp（YYYYMMDDHHMMSSsss） |

柜台收到委托确认后缓存 `ClOrdID <-> 交易所订单编号` 映射（沪 OrdCnfmID / 深 OrderID），撤单与对账由柜台据此补全，SDK 热路径不承载交易所字符串编号。

---

## 5. 消息定义

以下各表：Tag 为全局命名空间（FlexBin §17）分配；FastPath 偏移对齐规则按 FlexBin §11.4；bitmap 位为该消息内 optional 槽位编号。

### 5.1 NewOrderSingle 委托申报（0x0040，schema 0x0101）

| Tag | 字段 | 类型 | 必填 | bitmap | 语义 |
| --- | ---- | ---- | ---- | ------ | ---- |
| 1 | SeqNum | U64 | ✔ | - | 请求通道序号 |
| 2 | ClOrdID | U64 | ✔ | - | SDK 订单号，当日唯一，<= 9,999,999,999 |
| 11 | OrderQty | I64 | ✔ | - | 委托数量（股） |
| 10 | Price | DECIMAL | ✔ | - | 委托价格，市价类订单填 0 |
| 4 | SecurityID | U32 | ✔ | - | 证券代码（数值） |
| 9 | AccountID | U32 | ✔ | - | 0 = 会话主账户 |
| 5 | Market | U8 | ✔ | - | 市场 |
| 6 | Side | U8 | ✔ | - | 买卖方向 |
| 7 | OrdType | U8 | ✔ | - | 订单类型 |
| 8 | TimeInForce | U8 | - | bit0 | 缺失 = 0（当日有效） |

FastPath 布局（block_length = 48，bitmap 槽位 1/31 已用：bit0 = TimeInForce）：

| 偏移 | 字段 | 偏移 | 字段 |
| ---- | ---- | ---- | ---- |
| 0 | SeqNum | 24 | Price（9B，占 24-32，填充 33-35） |
| 8 | ClOrdID | 36 | SecurityID |
| 16 | OrderQty | 40 | AccountID |
| - | - | 44-47 | Market / Side / OrdType / TIF [opt] |

体长 = 8 + 48 = 56 字节；线上帧（12B 头 + 2B schema_id，无 CRC）= 70 字节。

### 5.2 OrderCancel 撤单申报（0x0041，schema 0x0102）

| Tag | 字段 | 类型 | 必填 | bitmap | 语义 |
| --- | ---- | ---- | ---- | ------ | ---- |
| 1 | SeqNum | U64 | ✔ | - | 请求通道序号 |
| 2 | ClOrdID | U64 | ✔ | - | 本撤单请求编号 |
| 3 | OrigClOrdID | U64 | ✔ | - | 被撤原订单号 |
| 4 | SecurityID | U32 | ✔ | - | 证券代码 |
| 9 | AccountID | U32 | ✔ | - | 0 = 会话主账户 |
| 5 | Market | U8 | ✔ | - | 市场 |
| 6 | Side | U8 | ✔ | - | 原订单方向（SDK 提供，免柜台查订单缓存） |

FastPath 布局（block_length = 40，填充 34-39）：

| 偏移 | 字段 |
| ---- | ---- |
| 0 / 8 / 16 | SeqNum / ClOrdID / OrigClOrdID |
| 24 / 28 | SecurityID / AccountID |
| 32 / 33 | Market / Side |

体长 = 48 字节；线上帧 = 62 字节。

撤单结果：成功 → OrderConfirm（ExecType=4）；失败 → CancelReject。柜台凭 OrigClOrdID 查缓存的交易所订单编号补全两市撤单报文（深市 OrderCancelRequest 的 OrderID/OrderQty、沪市直接使用 OrigClOrdID）。

### 5.3 OrderConfirm 确认（0x0042，schema 0x0103）

承载三种回报：委托确认（ExecType=0）、委托拒绝（ExecType=8，OrdRejReason 在场）、撤单确认（ExecType=4，OrigClOrdID 在场）。

| Tag | 字段 | 类型 | 必填 | bitmap | 语义 |
| --- | ---- | ---- | ---- | ------ | ---- |
| 1 | SeqNum | U64 | ✔ | - | 回报通道序号（缺口检测） |
| 12 | TransactTime | TIMESTAMP | ✔ | - | 交易所回报时间 |
| 2 | ClOrdID | U64 | ✔ | - | 订单号（撤单确认为撤单请求编号） |
| 3 | OrigClOrdID | U64 | - | bit0 | 撤单确认时 = 被撤订单号 |
| 11 | OrderQty | I64 | ✔ | - | 委托数量回显 |
| 21 | LeavesQty | I64 | ✔ | - | 剩余数量 |
| 15 | OrdRejReason | U16 | - | bit1 | ExecType=8 时在场（默认 0） |
| 13 | ExecType | U8 | ✔ | - | 0/4/8 |
| 14 | OrdStatus | U8 | ✔ | - | 订单状态 |
| 4 | SecurityID | U32 | ✔ | - | 回显 |
| 5 | Market | U8 | ✔ | - | 回显 |
| 6 | Side | U8 | ✔ | - | 回显 |

FastPath 布局（block_length = 64，填充 58-63）：

| 偏移 | 字段 | 偏移 | 字段 |
| ---- | ---- | ---- | ---- |
| 0 | SeqNum | 32 | OrderQty |
| 8 | TransactTime | 40 | LeavesQty |
| 16 | ClOrdID | 48 | OrdRejReason [opt] |
| 24 | OrigClOrdID [opt] | 50-57 | ExecType / OrdStatus / SecurityID / Market / Side |

体长 = 72 字节；线上帧 = 86 字节。

### 5.4 CancelReject 撤单失败（0x0043，schema 0x0104）

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 1 | SeqNum | U64 | ✔ | 回报通道序号 |
| 12 | TransactTime | TIMESTAMP | ✔ | 交易所回报时间 |
| 2 | ClOrdID | U64 | ✔ | 撤单请求编号 |
| 3 | OrigClOrdID | U64 | ✔ | 被撤订单号 |
| 4 | SecurityID | U32 | ✔ | 回显 |
| 16 | CxlRejReason | U16 | ✔ | 撤单拒绝码（4.3 分段） |
| 14 | OrdStatus | U8 | ✔ | 原订单当前状态 |
| 5 | Market | U8 | ✔ | 回显 |

FastPath 布局（block_length = 40，无 optional 槽位分配）：

| 偏移 | 字段 |
| ---- | ---- |
| 0 / 8 / 16 / 24 | SeqNum / TransactTime / ClOrdID / OrigClOrdID |
| 32 / 36 / 38 / 39 | SecurityID / CxlRejReason / OrdStatus / Market |

体长 = 48 字节；线上帧 = 62 字节。

### 5.5 Trade 成交回报（0x0044，schema 0x0105）

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 1 | SeqNum | U64 | ✔ | 回报通道序号 |
| 12 | TransactTime | TIMESTAMP | ✔ | 交易所回报时间 |
| 2 | ClOrdID | U64 | ✔ | 订单号 |
| 17 | ExecID | U64 | ✔ | 柜台成交编号（柜台生成，当日唯一；与两市成交编号的映射由柜台留存） |
| 19 | LastQty | I64 | ✔ | 本次成交数量 |
| 20 | CumQty | I64 | ✔ | 累计成交数量 |
| 21 | LeavesQty | I64 | ✔ | 剩余数量 |
| 18 | LastPx | DECIMAL | ✔ | 本次成交价 |
| 4 | SecurityID | U32 | ✔ | 回显 |
| 5 | Market | U8 | ✔ | 回显 |
| 6 | Side | U8 | ✔ | 回显 |
| 14 | OrdStatus | U8 | ✔ | 1 = 部分成交，2 = 全部成交 |

FastPath 布局（block_length = 80，填充 65-67 及尾部 75-79）：

| 偏移 | 字段 | 偏移 | 字段 |
| ---- | ---- | ---- | ---- |
| 0 | SeqNum | 32 | LastQty |
| 8 | TransactTime | 40 | CumQty |
| 16 | ClOrdID | 48 | LeavesQty |
| 24 | ExecID | 56 | LastPx（9B，至 65） |
| 68 / 72 / 73 / 74 | SecurityID / Market / Side / OrdStatus | - | - |

体长 = 88 字节；线上帧 = 102 字节。

### 5.6 报文尺寸汇总

| 消息 | 体长 | 线上帧（12B 头 + 2B schema_id 上下文，无 CRC） | 参考：交易所报文体量级 |
| ---- | ---- | ---- | ---- |
| NewOrderSingle | 56 | 70 | 沪 NewOrderSingle 约 125B |
| OrderCancel | 48 | 62 | 沪约 100B / 深约 110B |
| OrderConfirm | 72 | 86 | 沪 Confirm 约 220B |
| CancelReject | 48 | 62 | 沪约 110B / 深约 130B |
| Trade | 88 | 102 | 沪 Report 约 190B |

---

## 6. 报文时序与订单状态机

```
SDK                          柜台                        交易所
 |--- NewOrderSingle -------->|--- 两市委托报文 ---------->|
 |<-- OrderConfirm(0) --------|<-- Confirm/ExecConfirm ----|   受理
 |                            |<-- Report/ExecReport ------|   (部分)成交
 |<-- Trade (1/2) ------------|                            |
 |--- OrderCancel ----------->|--- 两市撤单报文 ---------->|
 |<-- OrderConfirm(4) --------|<-- Confirm(ExecType=4) ----|   撤单成功
 |<-- CancelReject -----------|<-- CancelReject -----------|   撤单失败
 |<-- OrderConfirm(8) --------|<-- OrderReject/Confirm(8) -|   委托拒绝（终态）
```

订单状态推进（SDK 视角）：

```
提交 --> [Confirm(0)] 0 新订单 --> Trade*（1 部分成交 --> 2 全部成交）
                           |----> [Confirm(4)] 4 已撤销（终态）
提交 ----------------------|----> [Confirm(8)] 8 已拒绝（终态）
```

规则：

* 撤单失败（CancelReject）不改变订单状态，OrdStatus 字段回显原订单当前状态
* 同一 ClOrdID 的回报按 SeqNum 有序送达；SDK 检测到 SeqNum 跳号应触发回报补发（见 9.6-9.7）
* ExecID 当日唯一，SDK 可据此对成交去重

---

## 7. 与沪深协议的映射覆盖

### 7.1 消息级映射

| FCP | 上交所（SSE Binary v0.57） | 深交所（SZSE Binary v1.29） |
| ------ | ------------------------ | -------------------------- |
| NewOrderSingle | NewOrderSingle(58) | NewOrder(100101 等，ApplID 分业务) |
| OrderCancel | OrderCancel(61) | OrderCancelRequest(190007) |
| OrderConfirm(0/4/8) | Confirm(32, ExecType 0/4/8)、OrderReject(204)→ExecType=8 | ExecutionConfirm(200102 等, ExecType 0/4/8) |
| CancelReject | CancelReject(59) | CancelReject(290008) |
| Trade | Report(103) | ExecutionReport(200115 等, ExecType=F) |

### 7.2 委托申报字段来源（柜台组包时）

| 交易所字段 | 来源 |
| ---------- | ---- |
| ClOrdID / SecurityID / Side / OrdType / Price / OrderQty / TransactTime | FCP 报文（含枚举/格式转换） |
| Account / AccountID | AccountID 映射表（登录建立） |
| BizID / BizPbu / ClearingFirm / BranchID / OwnerType / CreditTag / UserInfo（沪） | 会话配置 |
| ApplID / SubmittingPBUID / SecurityIDSource / ClearingFirm / BranchID / OwnerType / OrderRestrictions / UserInfo（深） | 会话配置 |
| StopPx / MinQty / MaxPriceLevels / TimeInForce / CashMargin（深市扩展） | OrdType 映射规则 + 会话配置（4.2） |

### 7.3 回报归一化（柜台拆包时）

| 交易所字段 | 去向 |
| ---------- | ---- |
| ReportIndex / 分区号 | 柜台留存，归并为回报通道 SeqNum |
| OrdCnfmID / OrderID（交易所订单编号） | 柜台留存映射（撤单/对账用），不上 SDK 热路径 |
| TrdCnfmID / ExecID（交易所成交编号） | 柜台留存映射，SDK 侧用柜台 ExecID |
| OrdCnfmID 拒绝码 / OrdRejReason / CxlRejReason | 映射入 4.3 分段（透传段或柜台映射表） |
| CxlQty / GrossTradeAmt 等 | v0.1 舍弃（可由 Qty/LeavesQty/CumQty/LastPx 推导） |

---

## 8. 示例帧：NewOrderSingle

委托：买 600519，10000 股 @ 1700.55，限价，会话主账户。SeqNum=1，ClOrdID=100000001。

```
Header:
E5 F1        magic 0xF1E5（LE 线序）
01 00        FlexBin 版本 1.0
40 00        msg_type 0x0040（LE）
3A 00 00 00  body_length = 58（LE）= 2B 上下文 + 56B 消息体
12 00        flags = 0x0012（bit1 schema_id | bit4 FastPath）

Optional Context:
81 02        varint schema_id = 0x0101（257 = 0x81 0x02）

Body:
30 00        block_length = 48
01 00        schema_version = 1
00 00 00 00  bitmap：bit0=0（TIF 缺省=当日有效），其余槽位预留
01 00 00 00 00 00 00 00        @0  SeqNum = 1
01 E1 F5 05 00 00 00 00        @8  ClOrdID = 100000001 (0x5F5E101, LE)
10 27 00 00 00 00 00 00        @16 OrderQty = 10000 (0x2710, LE)
47 98 02 00 00 00 00 00 FE     @24 Price = 170055 × 10^-2 = 1700.55（mantissa 0x29847, scale 0xFE）
00 00 00 00                   @33 填充（3B）
C7 29 09 00                   @36 SecurityID = 600519 (0x929C7, LE)
00 00 00 00                   @40 AccountID = 0（会话主账户，必填）
01                            @44 Market = 1（上交所）
01                            @45 Side = 1（买）
01                            @46 OrdType = 1（限价）
00                            @47 TIF（缺失，填 0）
```

body_length 覆盖 Optional Context 与 Body（FlexBin §6.4）；帧总长 = 12 + 58 = **70 字节**。

---

## 9. 会话管理

会话消息全部采用 TLV 模式（字段表见下，编码规则依 FlexBin §8-§10；嵌套 OBJECT 内沿用全局 Tag）。

### 9.1 会话状态机

```
断开 --Logon--> 登录中 --LogonRsp(成功)--> 协商中 --SchemaNegotiateRsp--> 就绪 --Logout--> 断开
                     |--LogonRsp(失败)--> 断开
就绪: 心跳超时 / 不可恢复协议错误 / 日切 --> Logout --> 断开（重新 Logon → 重新协商）
```

* 仅"就绪"状态（登录成功且 Schema 协商完成）允许收发业务消息；否则对端以 Reject（reason=非就绪状态）回应
* 日切（柜台 TradeDate 变更）：柜台主动下发 Logout（reason=日切），SDK 重新 Logon，全部通道序号与 ClOrdID 空间重置

### 9.2 Logon 登录（0x0046，SDK → 柜台）

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 25 | ClientID | STRING_UTF8 | ✔ | SDK / 策略实例标识 |
| 26 | Token | BYTES | - | 认证凭据（签发机制由柜台部署定义；无认证部署可省略） |
| 23 | HeartBtInt | U16 | - | 建议心跳间隔（秒），缺省 1 |
| 27 | ClientVersion | STRING_UTF8 | - | SDK 版本号，可追溯 |
| 34 | LastReportSeq | U64 | ✔ | 断线恢复语义：0 = 无状态新会话（不重放历史）；N > 0 = SDK 已连续应用的最大回报序号，请求从 N+1 补发 |

### 9.3 LogonRsp 登录应答（0x0047，柜台 → SDK）

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 22 | SessionStatus | U16 | ✔ | 0=成功 1=认证失败 2=协议版本不兼容 3=交易日不符 4=重复登录 5=回报留存窗口不足 |
| 28 | TradeDate | U32 | ✔ | 当前交易日（YYYYMMDD 数值） |
| 23 | HeartBtInt | U16 | ✔ | 生效心跳间隔（秒），双向一致 |
| 29 | AccountBindings | ARRAY<OBJECT> | ✔ | 账户绑定表；每元素 OBJECT：AccountID(9, U32) / Market(5, U8) / AccountCode(30, STRING_UTF8 股东代码) |
| 24 | Text | STRING_UTF8 | - | 失败说明（窗口不足时给出可补发起点） |

登录成功后：回报通道自 max(LastReportSeq+1, 留存窗口起点) 续传/补发；请求通道序号重新计数，委托幂等依 9.7。

### 9.4 Logout 注销（0x0048，双向）

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 22 | SessionStatus | U16 | ✔ | 0=主动退出 1=心跳超时 2=协议错误 3=柜台关闭 4=日切 |
| 24 | Text | STRING_UTF8 | - | 说明 |

发出 Logout 后不得再发业务消息；收到后应回 Logout 并关闭连接。

### 9.5 Heartbeat 心跳（0x0049，双向）

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 37 | LastRecvSeqNum | U64 | ✔ | 本端在对向业务通道上已**连续**收到的最大序号（SDK 上报回报通道、柜台上报请求通道） |

* 心跳间隔内任一方向有消息（含业务消息）即刷新计时，不额外发心跳
* 超时 = 2 × HeartBtInt 无任何入向消息 → Logout（超时）并断开
* 对端比较 LastRecvSeqNum 与自身已发序号，可发现对端接收缺口，辅助触发补发

### 9.6 ReportSync / ReportSyncRsp 回报补发（0x004A / 0x004B）

ReportSync（SDK → 柜台）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 35 | FromSeqNum | U64 | ✔ | 请求补发的回报序号起点 |

ReportSyncRsp（柜台 → SDK）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 22 | SessionStatus | U16 | ✔ | 0=受理并立即开始补发 5=留存窗口不足 |
| 35 | FromSeqNum | U64 | - | 实际补发起点（窗口不足时 = 留存最早序号） |
| 36 | ToSeqNum | U64 | - | 柜台当前最大回报序号 |
| 24 | Text | STRING_UTF8 | - | 说明 |

### 9.7 序号恢复、补发与去重（强制）

* 柜台重发的回报**保留原始 SeqNum**；SDK 严格按 SeqNum 单调应用：
  * `seq <= 已应用最大值` → 丢弃（重复）
  * `seq == 已应用最大值 + 1` → 应用
  * `seq > 已应用最大值 + 1` → 缺口，缓存后续回报并发起 ReportSync
* 由此无需 PossDup 之类的重发标志位，SDK 侧天然幂等
* 请求通道幂等以 ClOrdID 当日唯一实现：断线重连后重发同 ClOrdID 委托，柜台命中订单缓存回放原回报，不二次申报交易所
* 日切后所有通道序号归 1，ClOrdID 空间重置

### 9.8 Reject 会话级拒绝（0x004C，双向）

帧校验通过但会话层无法处理时的 NACK；**业务性拒绝不走本消息**（委托拒绝走 OrderConfirm(ExecType=8)）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 31 | RefSeqNum | U64 | ✔ | 被拒消息的序号 |
| 32 | RefMsgType | U16 | ✔ | 被拒消息类型 |
| 33 | SessionRejectReason | U16 | ✔ | 1=未知 msg_type 2=schema 不匹配 3=body_length 超限 4=解码失败 5=未登录 6=非就绪状态 |
| 24 | Text | STRING_UTF8 | - | 说明 |

不可恢复错误（如解码失败）柜台可紧随 Logout（协议错误）断开连接。

### 9.9 查询消息（0x0050-0x0057，TLV 模式，M4a）

查询均为冷路径（SDK 发起→柜台冷线程快照读→TLV 编码），不影响热路径。
应答可能多条；最后一条以 IsLast=TRUE 标记。

#### QueryAccount / QueryAccountRsp

QueryAccount（0x0050）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 9 | AccountID | U32 | - | 0=全部 |

QueryAccountRsp（0x0051）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 22 | SessionStatus | U16 | ✔ | 0=成功 |
| 9 | AccountID | U32 | ✔ | 账户 |
| 5 | Market | U8 | ✔ | 市场 |
| 60 | Available | DECIMAL | ✔ | 可用资金 |
| 61 | Frozen | DECIMAL | ✔ | 冻结资金 |
| 62 | TotalEquity | DECIMAL | ✔ | 总资金 |
| 63 | Currency | STRING_UTF8 | - | 缺省 CNY |
| 64 | IsLast | BOOL | ✔ | 最后一条 |

#### QueryPosition / QueryPositionRsp

QueryPosition（0x0052）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 9 | AccountID | U32 | - | 0=全部 |
| 4 | SecurityID | U32 | - | 0=全部证券 |

QueryPositionRsp（0x0053）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 22 | SessionStatus | U16 | ✔ | 0=成功 |
| 9 | AccountID | U32 | ✔ | 账户 |
| 4 | SecurityID | U32 | ✔ | 证券 |
| 5 | Market | U8 | ✔ | 市场 |
| 65 | TotalQty | I64 | ✔ | 总持仓 |
| 21 | LeavesQty | I64 | ✔ | 可用持仓 |
| 66 | FrozenQty | I64 | ✔ | 冻结数量 |
| 67 | CostPrice | DECIMAL | ✔ | 成本价 |
| 68 | MarketPx | DECIMAL | - | 最新价 |
| 69 | PnL | DECIMAL | - | 浮动盈亏 |
| 64 | IsLast | BOOL | ✔ | 最后一条 |

#### QueryOrder / QueryOrderRsp

QueryOrder（0x0054）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 2 | ClOrdID | U64 | - | 0=全部 |

QueryOrderRsp（0x0055）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 22 | SessionStatus | U16 | ✔ | 0=成功 |
| 2 | ClOrdID | U64 | ✔ | 订单号 |
| 4 | SecurityID | U32 | ✔ | 证券 |
| 5 | Market | U8 | ✔ | 市场 |
| 6 | Side | U8 | ✔ | 方向 |
| 14 | OrdStatus | U8 | ✔ | 状态 |
| 10 | Price | DECIMAL | ✔ | 委托价 |
| 11 | OrderQty | I64 | ✔ | 委托量 |
| 20 | CumQty | I64 | ✔ | 累计成交 |
| 21 | LeavesQty | I64 | ✔ | 剩余 |
| 12 | TransactTime | TIMESTAMP | ✔ | 最后变更 |
| 64 | IsLast | BOOL | ✔ | 最后一条 |

#### QueryTrade / QueryTradeRsp

QueryTrade（0x0056）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 2 | ClOrdID | U64 | - | 0=全部 |
| 17 | ExecID | U64 | - | 0=全部 |

QueryTradeRsp（0x0057）：

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 22 | SessionStatus | U16 | ✔ | 0=成功 |
| 2 | ClOrdID | U64 | ✔ | 订单号 |
| 17 | ExecID | U64 | ✔ | 成交编号 |
| 4 | SecurityID | U32 | ✔ | 证券 |
| 5 | Market | U8 | ✔ | 市场 |
| 6 | Side | U8 | ✔ | 方向 |
| 18 | LastPx | DECIMAL | ✔ | 成交价 |
| 19 | LastQty | I64 | ✔ | 成交量 |
| 12 | TransactTime | TIMESTAMP | ✔ | 成交时间 |
| 64 | IsLast | BOOL | ✔ | 最后一条 |

### 9.10 Logon 示例帧（TLV 模式）

ClientID = "alpha-1"，HeartBtInt = 1s，LastReportSeq = 0（新会话）：

```
Header:
E5 F1        magic 0xF1E5（LE 线序）
01 00        FlexBin 版本 1.0
46 00        msg_type 0x0046（LE）
18 00 00 00  body_length = 24（LE）
00 00        flags = 0（TLV 模式，无 schema_id）

Body:
19 81 07 61 6C 70 68 61 2D 31   tag=25 ClientID  STRING_UTF8 len=7 "alpha-1"
17 06 01 00                     tag=23 HeartBtInt U16 = 1
22 0A 00 00 00 00 00 00 00 00   tag=34 LastReportSeq U64 = 0
```

帧总长 = 12 + 24 = 36 字节。

### 9.11 Schema 协商（0x004D / 0x004E）

解决两端协议版本或 Schema 版本不一致时的编解码一致性问题：会话就绪前双方交换 Schema 能力，**柜台权威选定**每条业务消息的编码方式，此后所有业务消息按选定结果编解码。

```
Logon → LogonRsp(成功) → SchemaNegotiate → SchemaNegotiateRsp → 就绪
```

* SDK 可在发出 Logon 后立即流水线发送 SchemaNegotiate（柜台在认证成功后处理），省一个 RTT
* 协商结果在会话生命周期内固定；重连后必须重新协商
* 未完成协商即发业务消息 → Reject（reason=非就绪状态）
* 协商为每会话一次的两条消息，微秒级开销，不进入热路径

**SchemaNegotiate（SDK → 柜台）：**

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 38 | SchemaCaps | ARRAY<OBJECT> | ✔ | SDK 本地已编译能力；元素：SchemaId(39, U16) / VerMax(40, U16) / VerMin(41, U16)；空数组 = 全部请求 TLV 降级 |
| 42 | WantDefine | BOOL | - | TRUE = 请求应答附带选定 Schema 的完整定义（动态解析用，见 9.10.2） |

**SchemaNegotiateRsp（柜台 → SDK）：**

| Tag | 字段 | 类型 | 必填 | 语义 |
| --- | ---- | ---- | ---- | ---- |
| 43 | NegotResults | ARRAY<OBJECT> | ✔ | 每条业务消息一项；元素：MsgType(44, U16) / EncodeMode(45, U8) / SchemaId(39, U16) / SchemaVer(46, U16，TLV/禁用时缺省) |
| 47 | SchemaDefines | ARRAY<OBJECT> | - | WantDefine=TRUE 时附带，结构见 9.10.2 |
| 24 | Text | STRING_UTF8 | - | 说明 |

**EncodeMode 语义（协商结果）：**

| 值 | 模式 | 条件与行为 |
| -- | ---- | ---- |
| 1 | FastPath | 双方版本区间（VerMin..VerMax）交集非空，取交集最高版；两端按该版本 block_length 编解码，**高版本端的尾部追加字段不发送**（FlexBin §11.5 截断规则） |
| 2 | TLV | 无公共 Schema 版本，但字段 Tag/Type 语义兼容（同一注册表）；该消息降级 TLV 编码（§5 字段表，optional 缺省即省略），自描述、无 Schema 依赖 |
| 3 | 禁用 | Tag 语义不兼容（跨 major 变更）；该消息不得收发，违者 Reject |

**版本选择（柜台权威、确定性算法）：**

```
chosen = min(SDK.VerMax, 柜台.VerMax)
chosen >= max(SDK.VerMin, 柜台.VerMin)  →  FastPath @ chosen
否则 Tag 语义兼容                        →  TLV
否则                                     →  禁用
```

#### 9.11.2 Schema 定义下发（动态解析）

SchemaDefines 元素 OBJECT：SchemaId(39, U16) / SchemaVer(46, U16) / MsgType(44, U16) / BlockLength(48, U16) / BitmapCap(49, U16) / Fields(50, ARRAY<OBJECT>)。

Fields 元素 OBJECT：FieldTag(51, U16) / FieldTypeId(52, U8，FlexBin 类型 ID) / FieldOffset(53, U16) / FieldSize(54, U8) / FieldPresence(55, U8，0=必填 1=optional，bitmap 位由 optional 字段顺序隐含) / FieldName(56, STRING_UTF8，可选，诊断用)。

SDK 侧校验与使用规则（强制）：

* 定义仅在协商阶段接受，会话中不再接受 Schema 下发
* 启用前校验：字段按 Offset 升序、无重叠、按自然大小对齐；BlockLength >= 末字段末偏移且 8 字节对齐；BitmapCap >= optional 字段所需容量
* 未知 FieldTag 的字段凭 **FieldSize** 直接跳过——定义自带尺寸，动态解析对未知字段同样可跳
* 动态解析为反射路径，性能低于编译期布局，仅作版本过渡期的兼容手段，不应长期依赖

#### 9.11.3 SchemaNegotiate 示例帧（TLV，含嵌套 ARRAY<OBJECT>）

SDK 本地能力：schema 0x0101（v1..1）、0x0102（v1..1），并请求定义下发：

```
Header:
E5 F1        magic 0xF1E5（LE 线序）
01 00        FlexBin 版本 1.0
4D 00        msg_type 0x004D（LE）
22 00 00 00  body_length = 34（LE）
00 00        flags = 0（TLV 模式）

Body:
26 84 1C                     tag=38 SchemaCaps ARRAY len=28
   83 02                     element_type=OBJECT, count=2
   0C  27 06 01 01  28 06 01 00  29 06 01 00
       ^len=12  SchemaId=0x0101   VerMax=1        VerMin=1
   0C  27 06 02 01  28 06 01 00  29 06 01 00
       ^len=12  SchemaId=0x0102   VerMax=1        VerMin=1
2A 01 01                     tag=42 WantDefine BOOL = TRUE
```

帧总长 = 12 + 34 = 46 字节。

---

## 10. 简化说明与扩展点

**v0.1 有意舍弃**（均可通过 FlexPath 演进规则加回）：

| 舍弃项 | 理由 | 加回方式 |
| ------ | ---- | -------- |
| 交易所订单/成交编号（字符串） | 热路径无需，柜台留存映射 | TLV 查询消息（对账用），或 FastPath 变长区（design.md §19.4） |
| 拒绝文本 RejectText | 拒绝码已够定位 | 同上 |
| CreditTag / CashMargin（信用交易） | v0.1 仅普通竞价 | M1 bitmap 预留位（如 bit2）+ 尾部追加 |
| Price 回显（确认消息） | ClOrdID 可关联原单 | 尾部追加字段 |
| CxlQty / GrossTradeAmt / 手续费 | 可推导 / 结算后数据 | 尾部追加或日终对账消息 |
| 深市市价单全部子类型参数（MinQty/MaxPriceLevels） | 极速场景以限价为主 | OrdType 映射扩展 + optional 字段 |

**已预留**：每消息 32 个 optional 槽位（现最多用 2）；尾部追加空间（block_length 截断规则）；0x0045-0x0049 消息号。

---

## 11. 注册表汇总（FCP 命名空间）

### 11.1 Tag（全局，FlexBin §17 规则）

| Tag | 字段 | 类型 | Tag | 字段 | 类型 |
| --- | ---- | ---- | --- | ---- | ---- |
| 1 | SeqNum | U64 | 12 | TransactTime | TIMESTAMP |
| 2 | ClOrdID | U64 | 13 | ExecType | U8 |
| 3 | OrigClOrdID | U64 | 14 | OrdStatus | U8 |
| 4 | SecurityID | U32 | 15 | OrdRejReason | U16 |
| 5 | Market | U8 | 16 | CxlRejReason | U16 |
| 6 | Side | U8 | 17 | ExecID | U64 |
| 7 | OrdType | U8 | 18 | LastPx | DECIMAL |
| 8 | TimeInForce | U8 | 19 | LastQty | I64 |
| 9 | AccountID | U32 | 20 | CumQty | I64 |
| 10 | Price | DECIMAL | 21 | LeavesQty | I64 |
| 11 | OrderQty | I64 | 22 | SessionStatus | U16 |
| 23 | HeartBtInt | U16 | 24 | Text | STRING_UTF8 |
| 25 | ClientID | STRING_UTF8 | 26 | Token | BYTES |
| 27 | ClientVersion | STRING_UTF8 | 28 | TradeDate | U32 |
| 29 | AccountBindings | ARRAY<OBJECT> | 30 | AccountCode | STRING_UTF8 |
| 31 | RefSeqNum | U64 | 32 | RefMsgType | U16 |
| 33 | SessionRejectReason | U16 | 34 | LastReportSeq | U64 |
| 35 | FromSeqNum | U64 | 36 | ToSeqNum | U64 |
| 37 | LastRecvSeqNum | U64 | 38 | SchemaCaps | ARRAY<OBJECT> |
| 39 | SchemaId | U16 | 40 | VerMax | U16 |
| 41 | VerMin | U16 | 42 | WantDefine | BOOL |
| 43 | NegotResults | ARRAY<OBJECT> | 44 | MsgType | U16 |
| 45 | EncodeMode | U8 | 46 | SchemaVer | U16 |
| 47 | SchemaDefines | ARRAY<OBJECT> | 48 | BlockLength | U16 |
| 49 | BitmapCap | U16 | 50 | Fields | ARRAY<OBJECT> |
| 51 | FieldTag | U16 | 52 | FieldTypeId | U8 |
| 53 | FieldOffset | U16 | 54 | FieldSize | U8 |
| 55 | FieldPresence | U8 | 56 | FieldName | STRING_UTF8 |

22-56 为会话/协商消息专用（39-41、44-46、48-56 主要用于嵌套 OBJECT 内）；
57-69 为查询消息专用（60 Available / 61 Frozen / 62 TotalEquity / 63 Currency / 64 IsLast / 65 TotalQty / 66 FrozenQty / 67 CostPrice / 68 MarketPx / 69 PnL）；
70-1023 预留（候选：ExchangeOrderID、SdkTime、CashMargin 等）。

### 11.2 msg_type / schema_id

见 3.1。FCP 业务消息占用 0x0040-0x0044，会话消息占用 0x0046-0x0057，schema_id 占用 0x0101-0x0105（仅 FastPath 业务消息需要，协商选定版本后生效）。

---

## 12. 性能特性

* 全消息 FastPath：偏移预计算、定长字段零分支直读；单条委托序列化为一次预分配 buffer 的定长写入
* 报文尺寸：委托 68B / 成交 100B，约为沪市原生报文的 40%-55%
* 固定 12B 头 + 8B FastPath 前缀为常数开销；紧凑帧头（design.md §19.3）落地后可再降 8-10B
* CRC-32C 硬件指令校验，开销数十纳秒级，默认开启
* 回报通道全数值字段，可直接 SIMD 批量解析 / 内核旁路直送策略内存
