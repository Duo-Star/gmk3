//! 油墨线条内置噪声 LUT。
//!
//! 启动时由确定性哈希生成一张 512×512 RG8 可平铺噪声纹理：
//! - R：低频周期值噪声（64 个晶格单元）；
//! - G：高频周期值噪声（160 个晶格单元，约 2.5× 基频）。
//!
//! 着色器只需一次 `textureSampleLevel` 采样即可同时取得两个八度，
//! 替代每片元多次整数哈希与插值；纹理生成是固定内置参数，不依赖外部资源。

/// 噪声纹理边长（像素）；`bytes_per_row = 512 * 2 = 1024`，满足 256 字节对齐。
pub const NOISE_TEX_SIZE: u32 = 512;
/// 纹理覆盖的低频晶格单元数（与 WGSL 的 `INK_TILE_CELLS` 保持一致）。
pub const NOISE_TILE_CELLS: f32 = 64.0;
/// 高频晶格单元数（相对低频 2.5×）。
pub const NOISE_HIGH_CELLS: f32 = 160.0;

/// 生成 RG8 纹理数据（长度 `SIZE * SIZE * 2`）。
pub fn noise_texture_rg8() -> Vec<u8> {
    let size = NOISE_TEX_SIZE as usize;
    let mut data = vec![0u8; size * size * 2];
    let inv = 1.0 / NOISE_TEX_SIZE as f32;
    for y in 0..size {
        let v = (y as f32 + 0.5) * inv;
        for x in 0..size {
            let u = (x as f32 + 0.5) * inv;
            let low = periodic_value_noise(u, v, NOISE_TILE_CELLS as u32, 0x9E37_79B9);
            let high = periodic_value_noise(u, v, NOISE_HIGH_CELLS as u32, 0x85EB_CA6B);
            let idx = (y * size + x) * 2;
            data[idx] = encode_unit(low);
            data[idx + 1] = encode_unit(high);
        }
    }
    data
}

#[inline]
fn encode_unit(v: f32) -> u8 {
    ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u8
}

/// 周期值噪声：晶格坐标按 `cells` 取模，保证纹理四边无缝且无重复接缝。
fn periodic_value_noise(u: f32, v: f32, cells: u32, seed: u32) -> f32 {
    let x = u * cells as f32;
    let y = v * cells as f32;
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let wx = fx * fx * (3.0 - 2.0 * fx);
    let wy = fy * fy * (3.0 - 2.0 * fy);

    let x0 = ix.rem_euclid(cells as i32) as u32;
    let y0 = iy.rem_euclid(cells as i32) as u32;
    let x1 = (x0 + 1) % cells;
    let y1 = (y0 + 1) % cells;

    let a = hash_unit(x0, y0, seed);
    let b = hash_unit(x1, y0, seed);
    let c = hash_unit(x0, y1, seed);
    let d = hash_unit(x1, y1, seed);
    let top = a + (b - a) * wx;
    let bottom = c + (d - c) * wx;
    top + (bottom - top) * wy
}

#[inline]
fn hash_unit(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 8_388_607.5 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_lut_is_deterministic_and_covers_range() {
        let a = noise_texture_rg8();
        let b = noise_texture_rg8();
        assert_eq!(a, b);
        assert_eq!(a.len(), (NOISE_TEX_SIZE * NOISE_TEX_SIZE * 2) as usize);
        assert!(a.chunks_exact(2).any(|p| p[0] < 64));
        assert!(a.chunks_exact(2).any(|p| p[0] > 192));
        assert!(a.chunks_exact(2).any(|p| p[1] < 64));
        assert!(a.chunks_exact(2).any(|p| p[1] > 192));
    }
}
