# FlexBin：从 FIX 到 SBE，一种可版本演进的高性能二进制协议设计
## FlexBin Protocol Specification v1.0-draft2

> A Version-Compatible High-Performance Binary FIX-like Protocol

---

## 1. 设计目标

FlexBin 是一种：

* 高性能二进制协议
* 基于 Tag 的可扩展结构
* 支持前向 / 后向版本兼容
* 同时支持 TLV 灵活模式与 FastPath 固定布局模式

设计理念结合：

* Financial Information eXchange（FIX）
* Simple Binary Encoding（SBE）
* Protocol Buffers（ProtoBuf）

---

## 2. 范围与约定

### 2.1 范围声明

FlexBin **只定义消息的编码与成帧（framing)**。

以下内容**不在**本规范范围内，由上层承载：

* 会话层语义：心跳、序列号、断线重连、重传 / 补发
* 参与方认证与加密传输（可叠加 TLS / QUIC）
* 消息路由与订阅语义

### 2.2 规范性语言

本文档使用 RFC 2119 风格的规范性语言：

| 关键词 | 含义 |
| ---- | ---- |
| 必须（MUST） | 绝对要求 |
| 不得（MUST NOT）   | 绝对禁止 |
| 应该（SHOULD） | 强烈建议，特殊情况可偏离 |
| 可以（MAY）      | 完全可选 |

---

## 3. 术语定义

| 术语                  | 含义                            |
| ------------------- | ----------------------------- |
| Tag                 | 字段唯一标识（全局命名空间）             |
| Type                | 字段数据类型                      |
| Wire Class          | 线型类别：定长（Fixed）/ 变长（Length-Delimited） |
| TLV                 | Tag-Length-Value 编码          |
| Schema              | 消息结构定义                      |
| FastPath            | 固定顺序零反射解析模式                 |
| Frame               | 一次完整传输单元：Header + Context + Body + Trailer |
| Trailer             | 帧尾可选的 CRC-32C 校验             |
| Presence Bitmap     | FastPath 中标记 optional 字段是否在场的位图 |
| block_length        | FastPath 布局区字节长度             |
| schema_version      | Schema 布局修订版本（区别于协议版本）       |
| Forward Compatible  | 新版本字段不影响旧客户端                |
| Backward Compatible | 旧字段在新版本中仍然可用                |

---

## 4. 协议总体结构

```
+---------------------------+
| Header（12 字节固定）        |
+---------------------------+
| Optional Context（可选）    |
+---------------------------+
| Message Body              |
+---------------------------+
| Trailer（可选，4 字节 CRC）  |
+---------------------------+
```

帧总长：

```
12 + body_length + (4 if flags.bit3)
```

---

## 5. 字节序与编码规范

* 多字节整数与浮点：Little Endian
* Varint：LEB128 编码（little-endian base-128）
* 浮点：IEEE-754

编码规范化要求（保证同一语义唯一字节序列）：

* Varint 必须输出最短编码；接收方必须拒绝超过 10 字节或非最短（overlong）的 varint
* BOOL 只允许 0x00（false）与 0x01（true），其他值必须拒绝
* STRING_UTF8 / BYTES 允许 length = 0（空值合法）

---

## 6. 协议头定义

固定 12 字节：

```c
struct FlexBinHeader {
    uint16  magic;          // 固定 0xF1E5
    uint8   version_major;
    uint8   version_minor;
    uint16  msg_type;
    uint32  body_length;
    uint16  flags;
}
```

### 6.1 Magic

固定值 `0xF1E5`。

由于协议为 Little Endian，其在线路上的字节序为 `E5 F1`（低字节在前）。实现与文档示例一律按线序书写。

Magic 用于快速识别协议，并在字节流损坏后支持重同步扫描。

### 6.2 Version

**协议版本（wire format 版本），与 Schema 版本（第 17 节）相互独立。**

* major：不兼容的线格式变更
* minor：兼容性变更（如新增类型 ID）

判定规则（接收方视角）：

* `version_major != 本端 major` → 必须拒绝该消息
* `发送方 minor > 接收方 minor` → 允许，接收方必须按第 9.2 节跳过规则忽略未知内容
* `发送方 minor <= 接收方 minor` → 正常解析

### 6.3 msg_type

* uint16，由 Schema 注册表分配，不可复用
* 分段治理：

| 区间             | 用途                    |
| -------------- | --------------------- |
| 0x0000         | 无效，保留                 |
| 0x0001 - 0x003F | 协议控制消息（握手、心跳、快照等，预留） |
| 0x0040 - 0x7FFF | 公开注册的业务消息             |
| 0x8000 - 0xFFFF | 私有 / 实验用途             |

### 6.4 body_length

**覆盖 Header 之后、Trailer 之前的全部字节**，即：

```
body_length = len(Optional Context) + len(Message Body)
```

* 不包含 12 字节 Header
* 不包含 4 字节 Trailer（若存在）

接收方读取流程因此完全确定：读 12 字节 Header → 按 body_length 读取 Context+Body → 若 flags.bit3=1 再读 4 字节 Trailer。

### 6.5 flags 位定义

| Bit  | 含义           | v1.0 状态            |
| ---- | ------------ | ------------------ |
| 0    | 压缩           | 预留，必须为 0（见第 19 节） |
| 1    | 存在 schema_id | 可用                  |
| 2    | Delta 编码     | 预留，必须为 0（见第 19 节） |
| 3    | CRC Trailer  | 可用                  |
| 4    | FastPath 模式  | 可用                  |
| 5-15 | 保留           | 必须为 0              |

接收方发现任何未知或预留位为 1：必须拒绝该消息（无法保证可正确解码）。

---

## 7. Optional Context

当 flags.bit1 = 1：

```
varint schema_id
```

* schema_id 标识本消息使用的 Schema（第 17 节注册表）
* TLV 模式：可以省略（会话已协商唯一 Schema 时）
* **FastPath 模式：必须携带**
* Optional Context 计入 body_length（见 6.4）

---

## 8. 消息体结构（TLV 模式）

消息体由多个字段顺序排列：

```
Field*
```

规则：

* 字段顺序不敏感
* **同一消息（含嵌套层级）内 tag 不得重复**；接收方遇到重复 tag 必须拒绝该消息
* 缺失的字段等价于取 Schema 默认值；发送方可以省略取默认值的字段以压缩体积

---

## 9. 字段编码与类型系统

### 9.1 统一布局

```
varint tag
uint8  type
[若 type >= 0x80] varint length
value
```

定长类型（type <= 0x7F）不携带 length；**一切变长类型（type >= 0x80）一律携带 varint length**，无例外。

### 9.2 跳过规则（前向兼容的基石）

跳过能力由 type ID 的**结构性区间**保证，与 Schema 无关：

| type 区间          | 类别 | 跳过方式                            |
| ---------------- | -- | -------------------------------- |
| 0x01 - 0x0E      | 定长 | 长度由定长表（9.3）直接确定               |
| 0x0F - 0x7F      | 保留 | 未分配；出现即协议错误，必须拒绝整条消息          |
| 0x80 - 0xFF      | 变长 | 读取 varint length 后跳过——**无论该类型是否已知** |

由此得出：

* 未知 tag 的字段总可以在 O(1) 时间内跳过（第 13.4 节前向兼容的实现基础）
* 未来新增类型只允许分配 0x86 - 0xFF，且必须为变长自描述布局；定长类型集合**永久封闭**，因为未知定长类型的长度不可推导

> 这是本协议从 ProtoBuf 的 wire-type 分类中吸取的关键设计：跳过未知内容只依赖封闭的线型规则，不依赖版本协商。

### 9.3 定长类型表（0x01 - 0x0E，集合永久封闭）

| ID   | 类型        | 字节数 | 说明                        |
| ---- | --------- | ---- | ------------------------- |
| 0x01 | BOOL      | 1    | 严格 0/1                    |
| 0x02 | CHAR      | 1    | 单字节 ASCII；文本请用 STRING_UTF8 |
| 0x03 | I8        | 1    |                           |
| 0x04 | U8        | 1    |                           |
| 0x05 | I16       | 2    |                           |
| 0x06 | U16       | 2    |                           |
| 0x07 | I32       | 4    |                           |
| 0x08 | U32       | 4    |                           |
| 0x09 | I64       | 8    |                           |
| 0x0A | U64       | 8    |                           |
| 0x0B | F32       | 4    |                           |
| 0x0C | F64       | 8    |                           |
| 0x0D | DECIMAL   | 9    | 见 9.5                     |
| 0x0E | TIMESTAMP | 8    | 见 9.6                     |

### 9.4 变长类型表（0x80 - 0xFF，开放扩展）

| ID   | 类型          | 说明                 |
| ---- | ----------- | ------------------ |
| 0x81 | STRING_UTF8 | UTF-8 字节序列         |
| 0x82 | BYTES       | 原始字节序列             |
| 0x83 | OBJECT      | 嵌套 TLV 字段集合       |
| 0x84 | ARRAY       | 同构元素序列             |
| 0x85 | MAP         | 键值对集合              |
| 0x86 - 0xFF | （未来扩展） | 必须为变长自描述布局，保证可跳过  |

### 9.5 DECIMAL（0x0D）

9 字节定长：

```
i64 mantissa（LE，8 字节）
i8 scale（1 字节）
```

数值语义：

```
value = mantissa × 10^scale
```

示例：价格 100.00 → mantissa = 10000, scale = -2。

### 9.6 时间戳约定

* TIMESTAMP（0x0E）：I64，自 1970-01-01T00:00:00Z UTC 起的**纳秒**数
* Schema 若使用 I64 表达时间，必须同样遵守此纪元与精度约定

---

## 10. 复合类型

三种复合类型均为变长类型，统一遵守 9.1 布局（带总 length）：

```
varint tag
uint8  type (0x83/0x84/0x85)
varint length        // 覆盖整个 payload
<payload>
```

### 10.1 OBJECT（0x83）

payload 为一组嵌套 TLV 字段：

```
<TLV 字段集合>
```

* 嵌套内部遵守与顶层相同的规则：tag 不得重复、未知 tag 按 9.2 跳过
* tag 命名空间为全局（第 17 节），嵌套层级同样适用

### 10.2 ARRAY（0x84）

payload：

```
varint element_type
varint count
<elements...>
```

元素编码通则（**适用于一切复合场景**）：

* 元素类型为定长（<= 0x0E）：元素裸排，无逐元素前缀
* 元素类型为变长（>= 0x80，含 STRING_UTF8、OBJECT、ARRAY、MAP）：**每个元素各自带 varint length 前缀**
* element_type 允许为 ARRAY / MAP（递归嵌套），受第 14 节深度限制约束

例：ARRAY of I32 = `element_type count` + count × 4 字节裸值（等价于 packed 数组）；ARRAY of OBJECT = 逐元素 `varint length + TLV 字段集合`。

### 10.3 MAP（0x85）

payload：

```
varint key_type
varint value_type
varint count
k1 v1 k2 v2 ...
```

* key_type 必须为定长标量（0x01 - 0x0E）或 STRING_UTF8（0x81）；不得使用复合类型作为 key
* 变长的 key / value 按元素编码通则逐个 length 前缀
* 键必须唯一；接收方不得依赖键的顺序

---

## 11. FastPath 模式

当 flags.bit4 = 1：消息体不使用 TLV，按 Schema 固定布局裸排字段。

### 11.1 约束

* **必须携带 schema_id**（flags.bit1 = 1）
* 只允许定长类型字段（0x01 - 0x0E）；变长数据不进入 FastPath（Symbol 应映射为 U16 instrument_id 等；SBE 式尾部变长区列入第 19 节路线图）
* 高频 Schema 可以用 I64 + Schema 级固定 scale 表达价格（如 ×10⁻⁸），以获得完美对齐；通用场景使用 DECIMAL

### 11.2 体结构

```
u16 block_length     // 布局区长度（bitmap + 字段区 + 填充）
u16 schema_version   // Schema 布局修订号
[presence bitmap]    // 仅当 Schema 含 optional 字段
<字段区：按 Schema 顺序、按对齐规则裸排>
<填充>
```

* body_length 必须 >= 4 + block_length；多出的尾部字节接收方必须忽略（演进基础，见 11.5）

### 11.3 Presence Bitmap

* Schema 含 optional 字段时，bitmap 位于体首前缀之后、字段区之前
* **bitmap 字节数在 Schema 首次发布时冻结**（如 2 字节 = 最多 16 个 optional 字段），后续演进不得超出容量
* 第 i 位 = 1 表示第 i 个 optional 字段在场；= 0 表示缺失，读取方应用其默认值
* bitmap 布局固定，保证字段区偏移在版本间稳定

### 11.4 对齐规则

* 每个字段起始偏移对齐到其自然大小（1 / 2 / 4 / 8）；DECIMAL 按 8 对齐，占 9 字节
* 填充字节必须写 0
* Schema 工具在发布时预计算全部偏移与 block_length，运行时零反射直读

### 11.5 版本演进（FastPath 专属规则）

* Schema 变更只允许**尾部追加**字段
* 接收方按 `min(自身 block_length, 消息 block_length)` 解析，多出的尾部字节必须忽略
* 追加 optional 字段不得超出 bitmap 冻结容量；容量耗尽 → 新增 msg_type 或升级 major
* 由此，FastPath 不再要求双方 Schema 逐字节一致，只需同源且遵守尾部追加纪律

### 11.6 布局示例

msg_type = 0x0042（QuoteSnapshot），schema_version = 3，无 optional 字段：

| 序 | 字段           | 类型      | 偏移  | 长度 |
| - | ------------ | ------- | --- | -- |
| 1 | InstrumentID | U16     | 0   | 2  |
| - | （填充）        | -       | 2   | 6  |
| 2 | BidQty       | I64     | 8   | 8  |
| 3 | AskQty       | I64     | 16  | 8  |
| 4 | BidPx        | DECIMAL | 24  | 9  |
| - | （填充）        | -       | 33  | 7  |
| 5 | AskPx        | DECIMAL | 40  | 9  |
| - | （尾部填充）     | -       | 49  | 7  |

block_length = 56，body_length = 4 + 56 = 60。

体起始字节：

```
38 00 03 00 | 07 00 | 00×6 | ...字段区...
```

---

## 12. 校验（Trailer）

当 flags.bit3 = 1，帧尾追加 4 字节：

```
u32 crc32c（LE）
```

定义：

* 算法：**CRC-32C（Castagnoli）**，多项式 0x1EDC6F41（反射 0x82F63B78），初始值与异或输出均为 0xFFFFFFFF（iSCSI 标准，具备 SSE4.2 / ARM CRC 硬件加速）
* **覆盖范围：Trailer 之前的全部字节**，即 Header + Optional Context + Message Body
* Trailer 不计入 body_length

处理管线（发送方）：

```
构建字段 → 序列化（TLV / FastPath）→ [压缩（预留，v1.0 必须为 0）] → 追加 CRC
```

接收方逆序执行：先校验 CRC，再解压（未来），再解析。CRC 覆盖的是线上最终字节。

---

## 13. 版本兼容与演进规则（强制）

### 13.1 不可复用 Tag

一旦分配，永久保留。弃用 tag 不得重新分配。

### 13.2 字段新增规则

* 只能新增 optional 字段
* 不得修改已有字段的 type
* 不得修改已有字段的语义

### 13.3 字段删除规则

* 只能标记弃用（deprecated）
* 不得从 Schema 中移除 tag

### 13.4 前向兼容（旧读者读新消息）

接收方**必须**按第 9.2 节结构性跳过规则忽略未知 tag 的字段。

该承诺的成立条件已内建于线型设计：未知变长类型凭 length 跳过，定长类型集合永久封闭，因此不存在"无法确定长度"的未知字段。

### 13.5 后向兼容（新读者读旧消息）

新增字段必须在 Schema 中声明默认值；缺失字段（TLV 省略 / FastPath bitmap 位为 0）时读取方应用默认值。

### 13.6 两层版本的关系

| 层次           | 载体                        | 管什么                 |
| ------------ | ------------------------- | -------------------- |
| 协议版本        | Header.version_major/minor | 线格式（Header、编码规则、类型 ID） |
| Schema 版本    | schema_version（FastPath）  | 字段布局（顺序、偏移、bitmap）   |

TLV 模式对 Schema 版本不敏感（自描述）；FastPath 依赖 11.5 的尾部追加纪律演进。

---

## 14. 安全限制

实现必须执行以下上限校验（默认值，部署可以调整，但不得取消校验）：

| 限制项                 | 默认值    |
| --------------------- | ------ |
| body_length           | <= 1 MiB |
| 嵌套深度（OBJECT/ARRAY/MAP） | <= 16  |
| ARRAY / MAP count     | <= 65535 |
| 单条消息字段总数（含嵌套）   | <= 4096 |
| varint 字节数           | <= 10  |

另：

* 所有读取操作必须做边界检查，越界即协议错误
* 超限时必须拒绝整条消息，不得部分解析

---

## 15. 示例

### 15.1 NewOrderSingle（TLV 模式，完整帧）

Schema（节选）：

| Tag | 名称      | 类型        |
| --- | ------- | --------- |
| 1   | ClOrdID | STRING_UTF8 |
| 2   | Symbol  | STRING_UTF8 |
| 3   | Side    | U8        |
| 4   | Qty     | I64       |
| 5   | Price   | DECIMAL   |

字段值：ClOrdID = "ORD123"，Symbol = "AAPL"，Side = 1（买），Qty = 1000，Price = 100.00（mantissa 10000，scale -2）。

Body（40 字节 = 0x28）：

```
01 81 06 4F 52 44 31 32 33     ; ClOrdID  tag=1 STRING_UTF8 len=6 "ORD123"
02 81 04 41 41 50 4C           ; Symbol   tag=2 STRING_UTF8 len=4 "AAPL"
03 04 01                       ; Side     tag=3 U8       1
04 09 E8 03 00 00 00 00 00 00  ; Qty      tag=4 I64      1000（LE）
05 0D 10 27 00 00 00 00 00 00 FE ; Price  tag=5 DECIMAL  mantissa=10000(LE) scale=-2(0xFE)
```

Header（msg_type = 0x0041，无 flags）：

```
E5 F1   ; magic 0xF1E5（LE 线序）
01 00   ; version 1.0
41 00   ; msg_type 0x0041（LE）
28 00 00 00 ; body_length 40（LE）
00 00   ; flags
```

完整帧（52 字节）：

```
E5F1 0100 4100 28000000 0000
0181 06 4F5244313233
0281 04 4141504C
0304 01
0409 E803000000000000
050D 1027000000000000FE
```

若启用 CRC：flags = 0x0008，帧尾追加 4 字节 CRC-32C（覆盖以上全部 52 字节）。

### 15.2 QuoteSnapshot（FastPath 模式）

见 11.6 布局示例。Header 中 flags = 0x0012（bit1 schema_id + bit4 FastPath），body_length = 60。

---

## 16. 性能设计原则

* 顺序内存布局，FastPath 偏移预计算、零反射直读
* 单次遍历解析
* 零拷贝字符串 / 字节切片（定长 buffer 生命周期管理）
* 复合类型凭总 length 实现 O(1) 跳过，跳过未知字段无需递归解析
* 预分配 buffer
* 定长 uint32 body_length：读取切分一次完成，利于 scatter-gather IO

---

## 17. Schema 注册表与治理

每个系统必须维护：

```
msg_type -> Schema
tag -> field definition
schema_id -> Schema（含布局签名）
```

治理规则：

* **Tag 为全局命名空间**（跨 msg_type 共享，FIX 风格），适用于所有嵌套层级
* Tag 分段建议：1 - 1023 标准字段；1024+ 机构自定义
* msg_type 分段见 6.3
* FastPath Schema 发布时冻结：字段顺序、bitmap 容量、对齐布局、block_length
* Schema 用 DSL 定义（DSL 语法见未来附录）

---

## 18. 与现有协议对比

| 协议                | 灵活      | 紧凑        | 版本兼容     | 极致性能   |
| ----------------- | ------- | --------- | -------- | ------ |
| FIX（ASCII tag-value） | ✔       | ✖         | ✔        | ✖      |
| SBE               | ✖       | ✔✔        | 中（尾部追加纪律） | ✔✔     |
| ProtoBuf          | ✔       | ✔         | ✔✔       | 中      |
| **FlexBin TLV 模式**  | ✔       | ✔（≈ProtoBuf，每字段多 1 字节 type） | ✔✔（结构性跳过） | 中-高 |
| **FlexBin FastPath 模式** | ✖（仅定长字段） | ✔✔        | ✔（尾部追加 + block_length 截断） | ✔✔ |

说明：TLV 模式每字段开销 = varint tag + 1 字节 type（+ 变长 length），比 ProtoBuf（tag 与 wire-type 合并为单 varint）约多 1 字节/字段，换取逐字段类型自描述与 Schema 漂移检测；极致性能由 FastPath 模式承担。

---

## 19. 扩展路线图（未纳入 v1.0）

以下能力在本版本中**仅预留 flags 位或规划，不定义语义**：

### 19.1 Delta 模式（bit2 预留）

仅传输变化字段。纳入前必须回答的开放问题：

* Delta 基线如何建立（需要 snapshot 消息类型与基线标识）
* 丢包检测与恢复（依赖会话层序列号）
* "字段未变化" 与 "optional 字段缺失" 的歧义消解
* 与 TLV / FastPath 的组合约束

### 19.2 压缩（bit0 预留）

* 算法注册表（候选：LZ4 block / zstd）
* 管线顺序已定为：序列化 → 压缩 → CRC（见第 12 节），CRC 覆盖压缩后字节

### 19.3 紧凑帧头

会话握手协商后省略 magic/version，将每消息开销降为 varint msg_type + varint length（2 - 4 字节），适配高频小消息。

### 19.4 FastPath 尾部变长区

SBE 式 varData：定长区持引用（offset + length），变长数据集中在尾部，使 FastPath 支持字符串字段。

### 19.5 其他

加密、Capability 协商、Schema 热升级。

---

## 20. 修订记录

### v1.0-draft2（2026-09-19，依据设计评审修订）

| 评审问题 | 处理 |
| ------ | -- |
| 示例编码错误（length=07 实为 6 字节；整数字节序写成 BE） | 第 15 节重写为含 Header 的完整帧，全部按 LE 线序 |
| ARRAY / MAP 无总长度，与 8.1 矛盾，未知字段无法 O(1) 跳过 | 第 9/10 节：变长类型统一携带总 length |
| 未知 type 无法确定长度，前向兼容存在漏洞 | 第 9.2 节：定长区间（永久封闭）/ 变长区间（结构性自描述）双区间设计 |
| FastPath 无法表达 optional 字段；演进策略缺失 | 第 11 节：presence bitmap（容量冻结）+ block_length/schema_version 前缀 + 尾部追加规则 |
| CRC 规格不完整（多项式、覆盖范围、与 body_length 边界、管线顺序） | 第 12 节：CRC-32C，覆盖 Header+Context+Body，Trailer 不计入 body_length |
| Delta 模式语义不可实现 | 移出 v1.0，bit2 预留；开放问题列入 19.1 |
| 变长元素逐元素长度规则只定义了 ARRAY\<OBJECT\> | 第 10.2 节元素编码通则，覆盖 MAP 与递归嵌套 |
| 缺 DECIMAL / 时间戳约定 | 新增 DECIMAL（0x0D）与 TIMESTAMP（0x0E） |
| body_length 是否含 Optional Context 不明 | 第 6.4 节：含 Context，不含 Header/Trailer |
| Tag 命名空间作用域未定义 | 第 17 节：全局命名空间 + 分段建议 |
| 重复 tag、空串、BOOL 取值、overlong varint 未定义 | 第 5/8 节编码规范化 |
| FastPath 对齐规则缺失 | 第 11.4 节 |
| 会话层定位不明 | 第 2.1 节范围声明 |
| 安全限制无数值 | 第 14 节默认值 |
| 对比表自评失真 | 第 18 节按双模式拆分并说明每字段开销 |
| msg_type 无保留区间；magic 线序易误读；无规范性语言 | 第 6.3 节分段、6.1 节线序说明、第 2.2 节 RFC 2119 |

---

## 21. 总结

FlexBin 是一个：

* Tag 驱动、线型双区间封闭（可 O(1) 跳过未知字段）
* Varint 紧凑编码
* TLV + FastPath 双模式（TLV 自描述、FastPath 零反射）
* 强版本约束（协议版本与 Schema 版本分层治理）
* 面向交易系统优化

的现代化二进制协议。

---
