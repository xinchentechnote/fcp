# fcp — FCP 协议层独立仓库

FCP v0.3-draft 柜台交易协议的**单一事实源仓库**：协议规格（fbdl DSL / 两份规格文档）与实现（Rust crate）同仓演进，由 `check-fbdl` 门禁强制对拍。

自 [flex-bin](https://github.com/xinchentechnote/flex-bin) 拆分而来（来源 commit `e3ab63f`，2026-10）。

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
| `fcp-spec.md` | FCP v0.3-draft 消息规格（原名 counter-sdk-protocol.md） |

## 验证

```sh
./scripts/test.sh            # fmt / clippy / test / check-fbdl（与 CI 同一套）
./scripts/test.sh --smoke    # 追加性能冒烟
```

## 发布

```sh
./scripts/package.sh              # 打包 target/package/*.crate
./scripts/package.sh --dry-publish
```

发布顺序：**先 `flexbin` 后 `fcp-proto`**（`fcp-proto` 依赖已发布到 registry 的 `flexbin`）。

> 仓库当前为**私有**：crates.io 发布会使源码公开，暂缓——私有阶段消费一律走 git tag，开源后再切 registry 依赖。

## 消费方式

```toml
[dependencies]
flexbin   = { git = "https://github.com/xinchentechnote/fcp.git", tag = "v0.3.0" }
fcp-proto = { git = "https://github.com/xinchentechnote/fcp.git", tag = "v0.3.0" }
```

同一 tag 保证两个 crate 的自洽快照；正式发布 crates.io 后切换为 `version = "0.3"` 依赖。

**私有仓库的拉取凭证**（`flexbin`/`fcp-proto` 依赖 URL 为 https）：

- 本地：`rust/.cargo/config.toml` 已设 `git-fetch-with-cli = true`，走系统 git 凭证（osxkeychain）；
  若本地惯用 SSH，可加 `git config --global url."git@github.com:xinchentechnote/fcp.git".insteadOf "https://github.com/xinchentechnote/fcp.git"`
- CI（如 flex-bin 的 rust-ci）：runner 无凭证，匿名拉取 404——以对该仓库只读的 fine-grained PAT
  配置 repo secret（flex-bin 用 `FCP_READ_TOKEN`），checkout 后执行
  `git config --global url."https://x-access-token:${{ secrets.FCP_READ_TOKEN }}@github.com/xinchentechnote/fcp.git".insteadOf "https://github.com/xinchentechnote/fcp.git"`

## 版本

workspace 统一从 `0.3.0` 起步，`flexbin` 与 `fcp-proto` 同节奏发版（强耦合，避免版本矩阵）。crate 版本与协议版本（0.3-draft）绑定标注。
