#!/usr/bin/env python3
"""汇总 criterion 基准结果为 Markdown 表格（GitHub Actions Job Summary 用）。

用法：python3 scripts/bench_summary.py [criterion 输出目录，默认 target/criterion]

读取每个基准 `<dir>/new/{benchmark.json, estimates.json}`，
按中位数与 95% 置信区间输出；有 Bytes 吞吐时折算 MiB/s。
"""

import json
import sys
from pathlib import Path


def load(criterion_dir: Path):
    rows = []
    for bj in sorted(criterion_dir.glob("**/new/benchmark.json")):
        est_path = bj.parent / "estimates.json"
        if not est_path.exists():
            continue
        bench = json.loads(bj.read_text(encoding="utf-8"))
        est = json.loads(est_path.read_text(encoding="utf-8"))
        median = est["median"]
        rows.append(
            (
                bench.get("title") or bench.get("full_id") or bj.parent.name,
                median["point_estimate"],
                median["confidence_interval"],
                (bench.get("throughput") or {}).get("Bytes"),
            )
        )
    return rows


def fmt_ns(ns: float) -> str:
    for unit, scale in (("s", 1e9), ("ms", 1e6), ("µs", 1e3)):
        if abs(ns) >= scale:
            return f"{ns / scale:.2f} {unit}"
    return f"{ns:.1f} ns"


def main() -> None:
    criterion_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/criterion")
    rows = load(criterion_dir)
    if not rows:
        print(f"未找到基准结果：{criterion_dir}", file=sys.stderr)
        sys.exit(1)

    print("## 基准结果（median，95% CI）")
    print()
    print("| 基准 | 中位数 | 置信区间 | 吞吐 |")
    print("| --- | --- | --- | --- |")
    for title, med, ci, nbytes in rows:
        half = (ci["upper_bound"] - ci["lower_bound"]) / 2 / med * 100
        if nbytes:
            mibs = nbytes / (med / 1e9) / (1024 * 1024)
            thr = f"{mibs:.0f} MiB/s"
        else:
            thr = "—"
        print(f"| `{title}` | {fmt_ns(med)} | ±{half:.1f}% | {thr} |")


if __name__ == "__main__":
    main()
