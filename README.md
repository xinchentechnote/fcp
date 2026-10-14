# fcp — FCP 协议层

FCP v0.3-draft 柜台交易协议的**单一事实源仓库**：协议规格（fbdl DSL / 两份规格文档）与实现（Rust crate）同仓演进，由 `check-fbdl` 门禁强制对拍。

## 成员

| crate | 说明 |
|---|---|
| `flexbin` | FlexBin v1.0-draft2 二进制协议编码核心（成帧 / TLV / FastPath / CRC-32C），协议无关，可独立复用/发布 |
| `fcp-proto` | FCP v0.3 消息定义与编解码（业务消息 FastPath 主模式 + TLV 降级；会话消息 TLV），依赖 `flexbin` |
| `xtask` | `check-fbdl` 对拍门禁：解析 fbdl，断言与 Rust 侧 tag 常量 / `FIELD_SPECS` / 布局参数完全一致（`publish = false`，不发布） |

## 事实源（规格文档）

| 文件 | 内容 |
|---|---|
| `fbsdk_bin_v0.3.fbdl` | 协议 DSL（FieldRegistry 注册表驱动版）。**变更一律先改 fbdl，再由对拍驱动代码修改** |
| `design.md` | FlexBin Protocol Specification v1.0-draft2（编码层规范） |
| `fcp-spec.md` | FCP v0.3-draft 消息规格 |

## 验证

```sh
./scripts/test.sh             # fmt / clippy / test / check-fbdl（与 CI 同一套）
./scripts/test.sh --smoke     # 追加性能冒烟
./scripts/test.sh --bench     # 追加 criterion 基准（快参数）
```

## 基准

协议序列化/反序列化基准位于 `fcp-proto/benches/proto_bench.rs`（criterion），覆盖：

* `fastpath/*`：业务消息（0x40-0x44）FastPath 主模式，全部 5 条消息的帧编码 + 体解码
* `tlv/*`：业务降级（NewOrderSingle）与会话消息（Logon / LogonRsp / QueryPositionRsp / Heartbeat）的 TLV 编码 + 体解码
* `frame_roundtrip/*`：完整接收路径（字节缓冲 → 帧头解析 → 模式分发）

```sh
cargo bench -p fcp-proto --bench proto_bench                    # 全量（默认参数）
cargo bench -p fcp-proto --bench proto_bench -- --save-baseline local
```

CI（`.github/workflows/bench.yml`，固定 ubuntu runner）每次运行把结果表写入 Job Summary 并上传 criterion 数据 artifact；push 到 main 时保存基线，PR 上用 `critcmp` 与 main 基线对比。性能为信息性指标，不设阈值门禁。`scripts/bench_summary.py` 负责把 criterion JSON 汇总为 Markdown。

## 发布

```sh
./scripts/package.sh              # 打包 target/package/*.crate
./scripts/package.sh --dry-publish
```

发布顺序：**先 `flexbin` 后 `fcp-proto`**（`fcp-proto` 依赖已发布到 registry 的 `flexbin`）。

## 消费方式

```toml
[dependencies]
flexbin   = { git = "https://github.com/xinchentechnote/fcp.git", tag = "v0.3.0" }
fcp-proto = { git = "https://github.com/xinchentechnote/fcp.git", tag = "v0.3.0" }
```

同一 tag 保证两个 crate 的自洽快照；正式发布 crates.io 后切换为 `version = "0.3"` 依赖。

## 版本

workspace 统一从 `0.3.0` 起步，`flexbin` 与 `fcp-proto` 同节奏发版（强耦合，避免版本矩阵）。crate 版本与协议版本（0.3-draft）绑定标注。
