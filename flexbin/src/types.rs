//! 基础语义类型：DECIMAL 与 TIMESTAMP（design.md §9.5-§9.6）。

use core::fmt;

/// 十进制定点数：`value = mantissa × 10^scale`，线上 9 字节（i64 mantissa LE + i8 scale）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Decimal {
    pub mantissa: i64,
    pub scale: i8,
}

impl Decimal {
    #[inline]
    pub const fn new(mantissa: i64, scale: i8) -> Self {
        Decimal { mantissa, scale }
    }

    /// 零值。
    pub const ZERO: Decimal = Decimal {
        mantissa: 0,
        scale: 0,
    };

    /// 有损转 f64（仅供展示/对账，禁止用于热路径价格计算）。
    #[inline]
    pub fn to_f64(self) -> f64 {
        self.mantissa as f64 * 10f64.powi(self.scale as i32)
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.mantissa;
        let s = self.scale as i32;
        if s >= 0 {
            let mut v = m;
            for _ in 0..s {
                v = v.checked_mul(10).ok_or(fmt::Error)?;
            }
            return write!(f, "{v}");
        }
        // 负 scale：按 10^|s| 拆整数/小数部分
        let div = 10i64.checked_pow((-s) as u32).ok_or(fmt::Error)?;
        let sign = if m < 0 { "-" } else { "" };
        let a = m.abs();
        let ip = a / div;
        let fp = a % div;
        if fp == 0 {
            write!(f, "{sign}{ip}")
        } else {
            let frac = format!("{fp:0width$}", width = (-s) as usize);
            let frac = frac.trim_end_matches('0');
            write!(f, "{sign}{ip}.{frac}")
        }
    }
}

/// 时间戳：UTC 1970 纪元纳秒（design.md §9.6），线上 8 字节 i64。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct Timestamp(pub i64);

impl Timestamp {
    #[inline]
    pub const fn from_nanos(n: i64) -> Self {
        Timestamp(n)
    }

    #[inline]
    pub const fn as_nanos(self) -> i64 {
        self.0
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}ns", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_display() {
        assert_eq!(Decimal::new(170055, -2).to_string(), "1700.55");
        assert_eq!(Decimal::new(10000, -2).to_string(), "100");
        assert_eq!(Decimal::new(-170055, -2).to_string(), "-1700.55");
        assert_eq!(Decimal::new(5, 0).to_string(), "5");
        assert_eq!(Decimal::new(0, 0).to_string(), "0");
        assert_eq!(Decimal::new(1, 3).to_string(), "1000");
        assert_eq!(Decimal::new(10, -1).to_string(), "1");
    }

    #[test]
    fn decimal_f64() {
        let d = Decimal::new(170055, -2);
        assert!((d.to_f64() - 1700.55).abs() < 1e-9);
    }
}
