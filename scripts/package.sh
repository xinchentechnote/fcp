#!/bin/sh
# 打包可发布 crate（flexbin / fcp-proto；xtask publish=false 不参与）
# 产物：target/package/*.crate
#
# 说明：
#   - --no-verify：跳过隔离构建校验（构建/测试已由 test.sh 与 CI 覆盖）；
#     verify 会剥离 path 依赖并去 registry 解析，要求依赖 crate 已先发布
#   - fcp-proto 依赖 flexbin：独立打包要求 flexbin 已在 registry。
#     未发布阶段此步预期失败并跳过——正式发布顺序：先 flexbin 后 fcp-proto
#   - --dry-publish：对 flexbin 执行 cargo publish --dry-run（访问 registry 索引）
set -eu
cd "$(dirname "$0")/.."

echo "=== package flexbin ==="
cargo package -p flexbin --no-verify

echo "=== package fcp-proto ==="
if cargo package -p fcp-proto --no-verify; then
    :
else
    echo "提示：fcp-proto 打包需 flexbin 已发布（发布顺序：flexbin → fcp-proto），本次跳过" >&2
fi

if [ "${1:-}" = "--dry-publish" ]; then
    echo "=== publish dry-run flexbin ==="
    cargo publish -p flexbin --dry-run --allow-dirty
fi

ls -lh target/package/*.crate 2>/dev/null || echo "无 .crate 产物"
