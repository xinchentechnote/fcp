#!/bin/sh
# 本地全量验证：fmt / clippy / 单测+集成测 / fbdl 对拍 /（可选 --smoke）性能冒烟
# 与 GitHub Actions ci 执行同一套检查
set -eu
cd "$(dirname "$0")/.."

echo "=== 1/6 rustfmt ==="
cargo fmt --all --check

echo "=== 2/6 clippy ==="
cargo clippy --workspace --all-targets -- -D warnings

echo "=== 3/6 cargo test ==="
cargo test --workspace

echo "=== 4/6 check-fbdl（DSL ↔ Rust 对拍） ==="
cargo run -p xtask -- check-fbdl

if [ "${1:-}" = "--smoke" ]; then
    echo "=== 5/6 性能冒烟（信息性输出，不设阈值） ==="
    cargo test --release -p fcp-proto --test smoke -- --ignored --nocapture
else
    echo "=== 5/6 跳过性能冒烟（--smoke 开启） ==="
fi
if [ "${1:-}" = "--bench" ]; then
    echo "=== 6/6 criterion 基准（快参数，结果仅本地参考） ==="
    cargo bench -p fcp-proto --bench proto_bench -- \
        --sample-size 20 --warm-up-time 1 --measurement-time 2
else
    echo "=== 6/6 跳过 criterion 基准（--bench 开启） ==="
fi
echo "ALL GREEN"
