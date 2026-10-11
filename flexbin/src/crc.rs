//! CRC-32C（Castagnoli，design.md §12）。
//!
//! 多项式 0x1EDC6F41（反射 0x82F63B78），初始值与异或输出 0xFFFFFFFF（iSCSI 标准）。
//! 纯 Rust slicing-by-8 表驱动实现；接口保持不变，后续可替换为硬件 intrinsic 版本。

const POLY_REFLECTED: u32 = 0x82F6_3B78;

const fn base_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                POLY_REFLECTED ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const fn fold(prev: &[u32; 256]) -> [u32; 256] {
    let base = base_table();
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let v = prev[i];
        t[i] = base[(v & 0xFF) as usize] ^ (v >> 8);
        i += 1;
    }
    t
}

const T0: [u32; 256] = base_table();
const T1: [u32; 256] = fold(&T0);
const T2: [u32; 256] = fold(&T1);
const T3: [u32; 256] = fold(&T2);
const T4: [u32; 256] = fold(&T3);
const T5: [u32; 256] = fold(&T4);
const T6: [u32; 256] = fold(&T5);
const T7: [u32; 256] = fold(&T6);

/// 计算 CRC-32C。
#[inline]
pub fn crc32c(data: &[u8]) -> u32 {
    let mut c: u32 = 0xFFFF_FFFF;
    let mut chunks = data.chunks_exact(8);
    for ch in chunks.by_ref() {
        let lo = u32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]);
        let (b4, b5, b6, b7) = (ch[4], ch[5], ch[6], ch[7]);
        c ^= lo;
        c = T7[(c & 0xFF) as usize]
            ^ T6[((c >> 8) & 0xFF) as usize]
            ^ T5[((c >> 16) & 0xFF) as usize]
            ^ T4[((c >> 24) & 0xFF) as usize]
            ^ T3[b4 as usize]
            ^ T2[b5 as usize]
            ^ T1[b6 as usize]
            ^ T0[b7 as usize];
    }
    for &b in chunks.remainder() {
        c = (c >> 8) ^ T0[((c ^ b as u32) & 0xFF) as usize];
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 字节级参考实现，用于交叉验证 slicing-by-8。
    fn crc32c_bytewise(data: &[u8]) -> u32 {
        let t = base_table();
        let mut c: u32 = 0xFFFF_FFFF;
        for &b in data {
            c = (c >> 8) ^ t[((c ^ b as u32) & 0xFF) as usize];
        }
        !c
    }

    #[test]
    fn known_vectors() {
        // RFC 3720 / iSCSI 标准测试向量
        assert_eq!(crc32c(b"123456789"), 0xE306_9283);
        assert_eq!(crc32c(b""), 0x0000_0000);
        // 交叉验证 slicing-by-8 与字节级实现一致（覆盖各种对齐与长度）
    }

    #[test]
    fn chunked_matches_bytewise() {
        let mut data = Vec::new();
        let mut x: u32 = 0x1234_5678;
        for _ in 0..1000 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            data.extend_from_slice(&x.to_le_bytes());
        }
        for len in [0usize, 1, 7, 8, 9, 15, 16, 17, 63, 64, 100, 999, 1000, 4000] {
            let d = &data[..len.min(data.len())];
            assert_eq!(crc32c(d), crc32c_bytewise(d), "len={len}");
        }
    }
}
