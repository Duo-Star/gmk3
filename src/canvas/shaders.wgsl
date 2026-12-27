struct CanvasUniforms {
    viewport_px: vec2<f32>,
    grid_mode: u32,
    minor_line_px: f32,
    grid_inv_col0: vec4<f32>,
    grid_inv_col1: vec4<f32>,
    grid_inv_col2: vec4<f32>,
    grid_minor_color: vec4<f32>,
    grid_major_color: vec4<f32>,
    major_line_px: f32,
    major_every: f32,
    show_horizon: u32,
    horizon_line_px: f32,
    horizon_glow_px: f32,
    view_kind: u32,
    _pad_compact: u32,
    compact_radius_grid: f32,
    horizon_abc: vec4<f32>,
    horizon_color: vec4<f32>,
    compact_e1: vec4<f32>,
    compact_e2: vec4<f32>,
    compact_normal: vec4<f32>,
    compact_grid_shift: vec4<f32>,
    compact_old_inf_color: vec4<f32>,
    compact_outer_bg: vec4<f32>,
    line_style: u32,
    pixels_per_point: f32,
    ink_freq: f32,
    _pad_style: f32,
    compact_world: vec4<f32>,
    world_inv_col0: vec4<f32>,
    world_inv_col1: vec4<f32>,
    world_inv_col2: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: CanvasUniforms;
@group(0) @binding(1)
var ink_noise_tex: texture_2d<f32>;
@group(0) @binding(2)
var ink_noise_sampler: sampler;

// ------------------------------------------------------------------
// 0. 无限射影网格（全屏 Quad + 解析导数 + 盒式滤波）
// ------------------------------------------------------------------
struct GridVertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_grid(@builtin(vertex_index) vid: u32) -> GridVertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    let ndc = corners[vid];
    var out: GridVertexOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.ndc = ndc;
    return out;
}

/// 精确 1D 盒式滤波覆盖率 + Nyquist 渐近均质混合：
/// - 在正常视口下输出恒定 `line_px` 宽度的无闪烁抗锯齿线；
/// - 在接近无穷远直线 `w_z -> 0` 时，平滑收敛到周期平均覆盖率 `max_frac`，无摩尔纹与接缝。
fn eval_grid_coverage(uv: vec2<f32>, uv_deriv: vec2<f32>, line_px: f32, max_frac: f32) -> f32 {
    // 每像素在格子坐标下的覆盖尺度（乘以 1.15 作为轻微抗锯齿羽化）
    let fp = max(uv_deriv * 1.15, vec2<f32>(1e-6));

    // 1. 真正绘制清晰线条时，允许线宽维持完整亮度直到接近 2px 间距（最高 50% 占空比）
    let line_w = min(line_px * uv_deriv, vec2<f32>(0.3));
    // 2. 进入亚像素过密区后的渐近平均亮度上限（防止地平线泛白过曝）
    let avg_w = min(line_px * uv_deriv, vec2<f32>(max_frac));

    let d_uv = abs(fract(uv - 0.5) - 0.5);
    let hw = 0.5 * line_w;
    let hp = 0.5 * fp;

    let overlap = max(min(d_uv + hp, hw) - max(d_uv - hp, -hw), vec2<f32>(0.0)) / fp;
    // 在间距 2px (uv_deriv = 0.5) 到 1px (uv_deriv = 1.0) 之间平滑过渡到均质雾化
    let nyquist_blend = clamp(uv_deriv * 2.0 - 1.0, vec2<f32>(0.0), vec2<f32>(1.0));
    let cov = mix(overlap, avg_w, nyquist_blend);
    return clamp(cov.x + cov.y - cov.x * cov.y, 0.0, 1.0);
}

// 网格评估结果：rgb 为已解混的线条/点颜色，alpha 为总不透明度。
struct GridStyle {
    rgb: vec3<f32>,
    alpha: f32,
};

// 点状网格：只在主要网格交点（m = uv / major_every 的整数格点）画实心圆点。
// 用局部雅可比 J = ∂m/∂px 把“到最近格点的 m 位移”反算为屏幕像素距离，
// 因此射影透视下圆点保持屏幕空间正圆；接近灭线时格点间距 < 3px 平滑淡出。
fn eval_dot_grid(
    uv: vec2<f32>,
    du_dx: f32,
    du_dy: f32,
    dv_dx: f32,
    dv_dy: f32,
) -> GridStyle {
    let inv_major = 1.0 / max(u.major_every, 1e-6);
    let a = du_dx * inv_major;
    let b = du_dy * inv_major;
    let c = dv_dx * inv_major;
    let d = dv_dy * inv_major;
    let det = a * d - b * c;
    let abs_det = abs(det);
    let spacing_px = 1.0 / sqrt(max(abs_det, 1e-12));
    let fade = smoothstep(3.0, 6.0, spacing_px);

    var out: GridStyle;
    out.rgb = u.grid_major_color.rgb;
    out.alpha = 0.0;
    if (fade > 0.001 && abs_det > 1e-12) {
        let m = uv * inv_major;
        let delta = floor(m + vec2<f32>(0.5)) - m;
        let dx_px = (d * delta.x - b * delta.y) / det;
        let dy_px = (-c * delta.x + a * delta.y) / det;
        let dist_px = length(vec2<f32>(dx_px, dy_px));
        let radius_px = max(1.9 * u.major_line_px, 1.4);
        let cov = 1.0 - smoothstep(max(radius_px - 0.75, 0.0), radius_px + 0.75, dist_px);
        out.alpha = u.grid_major_color.a * cov * fade;
    }
    return out;
}

struct GridLineCoverage {
    cov: f32,
    spacing: f32,
};

// 单族等距直线的屏幕像素覆盖率：q 为线族整数坐标（线在 q 为整数处），
// grad_px = ∂q/∂px（像素坐标梯度，模长 = 1 / 像素线距）。
fn eval_grid_line_px(q: f32, grad_px: vec2<f32>) -> GridLineCoverage {
    let g = length(grad_px);
    let spacing_px = 1.0 / max(g, 1e-8);
    let dq = abs(fract(q - 0.5) - 0.5);
    let dist_px = dq * spacing_px;
    let hw = 0.5 * u.major_line_px;
    let cov = 1.0 - smoothstep(max(hw - 0.75, 0.0), hw + 0.75, dist_px);
    let fade = smoothstep(1.5, 3.0, spacing_px);
    return GridLineCoverage(cov * fade, spacing_px);
}

// 正三角网格：在主要网格单位 m = uv / major_every 下取三族等距直线：
//   竖线 x = k；斜线 (√3·y ∓ x) / 2 = n。
// 三族法向单位长度、垂直间距均为 1（m 单位），因此线距相等、围成边长为
// 2/√3 个主要网格步长的正三角形；交点 (k, (2n+k)/√3) 即正三角格点。
fn eval_triangle_grid(
    uv: vec2<f32>,
    du_dx: f32,
    du_dy: f32,
    dv_dx: f32,
    dv_dy: f32,
) -> GridStyle {
    let inv_major = 1.0 / max(u.major_every, 1e-6);
    let m = uv * inv_major;
    let a = du_dx * inv_major;
    let b = du_dy * inv_major;
    let c = dv_dx * inv_major;
    let d = dv_dy * inv_major;

    let s32: f32 = 0.8660254037844386; // √3 / 2

    // 三族线 q 值与 ∂q/∂px（分别对屏幕 x、y 像素）
    let lv = eval_grid_line_px(m.x, vec2<f32>(a, b));
    let l1 = eval_grid_line_px(
        -0.5 * m.x + s32 * m.y,
        vec2<f32>(-0.5 * a + s32 * c, -0.5 * b + s32 * d)
    );
    let l2 = eval_grid_line_px(
        0.5 * m.x + s32 * m.y,
        vec2<f32>(0.5 * a + s32 * c, 0.5 * b + s32 * d)
    );

    let line_cov = 1.0 - (1.0 - lv.cov) * (1.0 - l1.cov) * (1.0 - l2.cov);
    var out: GridStyle;
    out.rgb = u.grid_major_color.rgb;
    out.alpha = u.grid_major_color.a * line_cov;
    return out;
}

// 统一网格评估：按 u.grid_mode 分派到普通/次要线网、点状网格或正三角网格。
// uv_deriv 是已按地平线过密区钳制后的 uv 每像素变化（供线网格 Nyquist 均质层），
// 而 du/dv 标量偏导保留原始值供点/三角网格计算精确屏幕距离与安全淡出。
fn eval_grid_pattern(
    uv: vec2<f32>,
    du_dx: f32,
    du_dy: f32,
    dv_dx: f32,
    dv_dy: f32,
    uv_deriv: vec2<f32>,
) -> GridStyle {
    if (u.grid_mode == 3u) {
        return eval_dot_grid(uv, du_dx, du_dy, dv_dx, dv_dy);
    }
    if (u.grid_mode == 4u) {
        return eval_triangle_grid(uv, du_dx, du_dy, dv_dx, dv_dy);
    }

    let major_every = max(u.major_every, 1e-6);
    var minor_a: f32 = 0.0;
    if (u.grid_mode == 2u) {
        let minor_cov = eval_grid_coverage(uv, uv_deriv, u.minor_line_px, 0.085);
        minor_a = u.grid_minor_color.a * minor_cov;
    }
    let major_uv = uv / major_every;
    let major_deriv = uv_deriv / major_every;
    let major_cov = eval_grid_coverage(major_uv, major_deriv, u.major_line_px, 0.05);
    let major_a = u.grid_major_color.a * major_cov;

    var out: GridStyle;
    out.alpha = major_a + minor_a * (1.0 - major_a);
    out.rgb = (u.grid_major_color.rgb * major_a
        + u.grid_minor_color.rgb * minor_a * (1.0 - major_a))
        / max(out.alpha, 1e-6);
    return out;
}

@fragment
fn fs_grid(in: GridVertexOut) -> @location(0) vec4<f32> {
    // ---- 灭线光晕（最底层）：无穷远直线处的细核心线 + 静态光晕 ----
    var h_a: f32 = 0.0;
    var h_rgb: vec3<f32> = vec3<f32>(0.0);
    if (u.show_horizon == 1u) {
        let ab2 = dot(u.horizon_abc.xy, u.horizon_abc.xy);
        if (ab2 > 1e-12) {
            let d_ndc = dot(u.horizon_abc.xy, in.ndc) + u.horizon_abc.z;
            let d_px = d_ndc * (0.5 * max(u.viewport_px.y, 1.0));
            let c_w = max(u.horizon_line_px, 0.5);
            let core = exp(-(d_px * d_px) / (c_w * c_w));
            h_a = u.horizon_color.a * min(0.85 * core, 1.0);
            h_rgb = u.horizon_color.rgb;
        }
    }

    // ---- 网格（画在灭线之上）----
    var g_a: f32 = 0.0;
    var g_rgb: vec3<f32> = vec3<f32>(0.0);
    if (u.grid_mode > 0u) {
        let c0 = u.grid_inv_col0.xyz;
        let c1 = u.grid_inv_col1.xyz;
        let c2 = u.grid_inv_col2.xyz;

        let w = c0 * in.ndc.x + c1 * in.ndc.y + c2;
        let ndc_per_px = 2.0 / max(u.viewport_px, vec2<f32>(1.0));
        let dw_dx = c0 * ndc_per_px.x;
        let dw_dy = c1 * ndc_per_px.y;

        let wz = w.z;
        let wz_safe = select(wz, select(1e-7, -1e-7, wz < 0.0), abs(wz) < 1e-7);
        let uv = w.xy / wz_safe;

        // 商法则解析导数：跨越 w_z = 0（地平线）时无 2x2 quad 块状伪影且永不归零
        let inv_wz2 = 1.0 / max(wz * wz, 1e-12);
        let du_dx = (wz * dw_dx.x - w.x * dw_dx.z) * inv_wz2;
        let du_dy = (wz * dw_dy.x - w.x * dw_dy.z) * inv_wz2;
        let dv_dx = (wz * dw_dx.y - w.y * dw_dx.z) * inv_wz2;
        let dv_dy = (wz * dw_dy.y - w.y * dw_dy.z) * inv_wz2;

        var uv_deriv = vec2<f32>(
            length(vec2<f32>(du_dx, du_dy)),
            length(vec2<f32>(dv_dx, dv_dy))
        );

        // 若像素距离地平线 w_z = 0 不足 1 像素（含灭点 w_x = w_z = 0），
        // 强制线网格进入过密均质区；点/三角网格由各自的线距淡出处理。
        let grad_wz_px = length(vec2<f32>(dw_dx.z, dw_dy.z));
        if (grad_wz_px > 1e-8 && abs(wz) < grad_wz_px) {
            uv_deriv = max(uv_deriv, vec2<f32>(u.major_every));
        }

        let style = eval_grid_pattern(uv, du_dx, du_dy, dv_dx, dv_dy, uv_deriv);
        g_a = style.alpha;
        g_rgb = style.rgb;
    }

    // 合成：灭线光晕在下，网格在上
    let a = g_a + h_a * (1.0 - g_a);
    if (a <= 0.001) {
        discard;
    }
    let rgb = (g_rgb * g_a + h_rgb * h_a * (1.0 - g_a)) / a;
    return vec4<f32>(rgb, a);
}

// ------------------------------------------------------------------
// 0.5 油墨线条（ink）：世界坐标锚定的内置噪声 LUT
// ------------------------------------------------------------------
// 噪声纹理覆盖 64 个低频晶格单元（R 通道）与 160 个高频单元（G 通道），
// 四边周期可无缝重复；每次采样同时拿两个八度，避免片元内多次哈希运算。
const INK_TILE_CELLS: f32 = 64.0;

// fw_cells 为世界坐标每物理像素对应多少个低频单元，用于亚像素淡出。
fn ink_rough(world_xy: vec2<f32>, seed: f32, side: f32, fw_cells: f32) -> f32 {
    let base = world_xy * u.ink_freq;
    let off = vec2<f32>(seed * 1.713 + side * 13.7, seed * 2.317 + side * 7.9);
    let uv = (base + off) * (1.0 / INK_TILE_CELLS);
    let n = textureSampleLevel(ink_noise_tex, ink_noise_sampler, uv, 0.0).rg * 2.0 - 1.0;
    let fade1 = 1.0 - smoothstep(0.28, 0.85, fw_cells);
    let fade2 = 1.0 - smoothstep(0.24, 0.80, fw_cells * 2.5);
    return n.x * 0.50 * fade1 + n.y * 0.50 * fade2;
}

// 油墨半宽限制在原挤出 quad 的 AA 边界内（quad 半宽 = hw + 1px，AA 外沿 +0.75px）：
// 允许最多向外 +0.25px、向内形成不规则缺刻；不扩大四边形，避免额外片元。
fn ink_half_width(hw: f32, rough: f32, ppp: f32) -> f32 {
    let base = hw * 1.06;
    // 油墨起伏幅度：在基础档位上增强 1.25 倍（向内缺刻为主，外沿仍受 quad 边界约束）。
    let amp = min(hw * 0.55, 0.65 * max(ppp, 0.25)) * 1.25;
    let min_hw = max(hw - amp, hw * 0.45);
    let max_hw = hw + 0.25;
    return clamp(base + rough * amp, min_hw, max_hw);
}

fn ink_world_from_ndc(ndc: vec2<f32>) -> vec3<f32> {
    return u.world_inv_col0.xyz * ndc.x
        + u.world_inv_col1.xyz * ndc.y
        + u.world_inv_col2.xyz;
}

// 平面视图：解析求 world_xy 对物理像素的导数（不依赖导数内置函数，保持 uniform 控制流）。
// world_xy = h.xy / h.z，h = H_inv * [ndc, 1]。
fn ink_projective_fw_cells(world_xy: vec2<f32>, safe_w: f32) -> f32 {
    let inv_w = 1.0 / safe_w;
    let dw_dx = (u.world_inv_col0.xy - world_xy * u.world_inv_col0.z) * inv_w;
    let dw_dy = (u.world_inv_col1.xy - world_xy * u.world_inv_col1.z) * inv_w;
    let px = vec2<f32>(
        2.0 / max(u.viewport_px.x, 1.0),
        2.0 / max(u.viewport_px.y, 1.0)
    );
    let dx = dw_dx * px.x;
    let dy = dw_dy * px.y;
    let fw_world = max(abs(dx.x) + abs(dy.x), abs(dx.y) + abs(dy.y));
    return fw_world * u.ink_freq;
}

// 压缩视图：world_xy = R * q.xy / (-q.z) + center，解析求对物理像素的导数。
fn ink_compact_fw_cells(
    q: vec3<f32>,
    dq_dx: vec3<f32>,
    dq_dy: vec3<f32>,
    safe_w: f32
) -> f32 {
    let r_scale = u.compact_world.z;
    let inv_z2 = 1.0 / max(safe_w * safe_w, 1e-12);
    let dx_x = r_scale * (dq_dx.x * safe_w + q.x * dq_dx.z) * inv_z2;
    let dx_y = r_scale * (dq_dx.y * safe_w + q.y * dq_dx.z) * inv_z2;
    let dy_x = r_scale * (dq_dy.x * safe_w + q.x * dq_dy.z) * inv_z2;
    let dy_y = r_scale * (dq_dy.y * safe_w + q.y * dq_dy.z) * inv_z2;
    let fw_world = max(abs(dx_x) + abs(dy_x), abs(dx_y) + abs(dy_y));
    return fw_world * u.ink_freq;
}

// ------------------------------------------------------------------
// 1. 直线（NDC 截断 + 法线挤出矩形）
// ------------------------------------------------------------------
struct LineVertexIn {
    @location(0) pos_ndc: vec2<f32>,
    @location(1) edge_dist_px: f32,
    @location(2) half_width_px: f32,
    @location(3) color: vec4<f32>,
    @location(4) stroke_seed: f32,
};

struct LineVertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) edge_dist_px: f32,
    @location(1) half_width_px: f32,
    @location(2) color: vec4<f32>,
    @location(3) ndc: vec2<f32>,
    @location(4) stroke_seed: f32,
};

@vertex
fn vs_line(in: LineVertexIn) -> LineVertexOut {
    var out: LineVertexOut;
    out.clip_pos = vec4<f32>(in.pos_ndc, 0.0, 1.0);
    out.edge_dist_px = in.edge_dist_px;
    out.half_width_px = in.half_width_px;
    out.color = in.color;
    out.ndc = in.pos_ndc;
    out.stroke_seed = in.stroke_seed;
    return out;
}

@fragment
fn fs_line(in: LineVertexOut) -> @location(0) vec4<f32> {
    let d = abs(in.edge_dist_px);
    var hw = in.half_width_px;
    // 仅平面视图应用油墨；压缩视图的 line_pipeline 只用于选中骈点波浪。
    if (u.line_style == 1u && u.view_kind == 0u && in.stroke_seed >= 0.0) {
        let h = ink_world_from_ndc(in.ndc);
        let ok = abs(h.z) > 1e-4;
        let safe_w = select(1.0, h.z, ok);
        let world_xy = select(vec2<f32>(0.0), h.xy / safe_w, ok);
        let fw_cells = ink_projective_fw_cells(world_xy, safe_w);
        let side = select(-1.0, 1.0, in.edge_dist_px >= 0.0);
        let rough = select(0.0, ink_rough(world_xy, in.stroke_seed, side, fw_cells), ok);
        hw = ink_half_width(hw, rough, u.pixels_per_point);
    }
    let alpha = 1.0 - smoothstep(max(hw - 0.75, 0.0), hw + 0.75, d);
    if (alpha <= 0.001) {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

// ------------------------------------------------------------------
// 2. 圆锥曲线（Instanced 全屏矩形 + 隐式二次型解析梯度距离场）
// ------------------------------------------------------------------
struct ConicInstanceIn {
    @location(0) quad_abc: vec3<f32>,
    @location(1) quad_def: vec3<f32>,
    @location(2) half_width_px: f32,
    @location(3) color: vec4<f32>,
    @location(4) stroke_seed: f32,
};

struct ConicVertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
    @location(1) quad_abc: vec3<f32>,
    @location(2) quad_def: vec3<f32>,
    @location(3) half_width_px: f32,
    @location(4) color: vec4<f32>,
    @location(5) stroke_seed: f32,
};

@vertex
fn vs_conic(@builtin(vertex_index) vid: u32, inst: ConicInstanceIn) -> ConicVertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    let ndc = corners[vid];

    var out: ConicVertexOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.ndc = ndc;
    out.quad_abc = inst.quad_abc;
    out.quad_def = inst.quad_def;
    out.half_width_px = inst.half_width_px;
    out.color = inst.color;
    out.stroke_seed = inst.stroke_seed;
    return out;
}

@fragment
fn fs_conic(in: ConicVertexOut) -> @location(0) vec4<f32> {
    let x = in.ndc.x;
    let y = in.ndc.y;
    let a = in.quad_abc.x;
    let b = in.quad_abc.y;
    let c = in.quad_abc.z;
    let d = in.quad_def.x;
    let e = in.quad_def.y;
    let f = in.quad_def.z;

    let val = a * x * x + 2.0 * b * x * y + c * y * y + 2.0 * d * x + 2.0 * e * y + f;
    let dv_dx = 2.0 * (a * x + b * y + d);
    let dv_dy = 2.0 * (b * x + c * y + e);

    let grad_px = vec2<f32>(
        dv_dx * (2.0 / max(u.viewport_px.x, 1.0)),
        dv_dy * (2.0 / max(u.viewport_px.y, 1.0))
    );
    let sd_px = val / max(length(grad_px), 1e-6);
    let dist_px = abs(sd_px);

    var hw = in.half_width_px;
    // 全屏四边形：先粗筛再计算油墨噪声，避免整屏像素支付噪声成本。
    if (dist_px > hw * 1.7 + 1.5) {
        discard;
    }
    if (u.line_style == 1u && in.stroke_seed >= 0.0) {
        let h = ink_world_from_ndc(in.ndc);
        let ok = abs(h.z) > 1e-4;
        let safe_w = select(1.0, h.z, ok);
        let world_xy = select(vec2<f32>(0.0), h.xy / safe_w, ok);
        let fw_cells = ink_projective_fw_cells(world_xy, safe_w);
        let side = select(-1.0, 1.0, val >= 0.0);
        let rough = select(0.0, ink_rough(world_xy, in.stroke_seed, side, fw_cells), ok);
        hw = ink_half_width(hw, rough, u.pixels_per_point);
    }
    let alpha = 1.0 - smoothstep(max(hw - 0.75, 0.0), hw + 0.75, dist_px);
    if (alpha <= 0.001) {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

// ------------------------------------------------------------------
// 3. 点（Instanced 像素矩形 + 形状 SDF + 选中光晕）
// ------------------------------------------------------------------
struct PointInstanceIn {
    @location(0) center_ndc: vec2<f32>,
    @location(1) radius_px: f32,
    @location(2) color: vec4<f32>,
    @location(3) shape: u32,
    @location(4) selected: u32,
};

struct PointVertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_px: vec2<f32>,
    @location(1) radius_px: f32,
    @location(2) color: vec4<f32>,
    @location(3) @interpolate(flat) shape: u32,
    @location(4) @interpolate(flat) selected: u32,
};

@vertex
fn vs_point(@builtin(vertex_index) vid: u32, inst: PointInstanceIn) -> PointVertexOut {
    var offsets = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    // 选中时矩形需覆盖 2.0 倍半径的光晕
    let halo_scale = select(1.0, 2.0, inst.selected == 1u);
    let pad = inst.radius_px * halo_scale + 1.5;
    let local_px = offsets[vid] * pad;
    let offset_ndc = vec2<f32>(
        local_px.x * (2.0 / max(u.viewport_px.x, 1.0)),
        local_px.y * (2.0 / max(u.viewport_px.y, 1.0))
    );

    var out: PointVertexOut;
    out.clip_pos = vec4<f32>(inst.center_ndc + offset_ndc, 0.0, 1.0);
    out.local_px = local_px;
    out.radius_px = inst.radius_px;
    out.color = inst.color;
    out.shape = inst.shape;
    out.selected = inst.selected;
    return out;
}

@fragment
fn fs_point(in: PointVertexOut) -> @location(0) vec4<f32> {
    let r = in.radius_px;
    let dist = length(in.local_px);

    // ---- 基础形状覆盖率（0 solid / 1 hollow / 2 cross / 3 dotted）----
    var a: f32;
    if (in.shape == 1u) {
        // 空心圆环：|dist - r| < 环宽
        let hw = max(1.0, 0.22 * r);
        let d = abs(dist - r);
        a = 1.0 - smoothstep(max(hw - 0.75, 0.0), hw + 0.75, d);
    } else if (in.shape == 2u) {
        // 十字：横竖两盒 SDF 的并集
        let hw = max(0.8, 0.25 * r);
        let dx = abs(in.local_px.x);
        let dy = abs(in.local_px.y);
        let d = min(max(dy - hw, dx - r), max(dx - hw, dy - r));
        a = 1.0 - smoothstep(-0.75, 0.75, d);
    } else {
        // solid / dotted：实心圆（dotted 缩小半径）
        let rr = select(r, 0.55 * r, in.shape == 3u);
        a = 1.0 - smoothstep(max(rr - 0.75, 0.0), rr + 0.75, dist);
    }

    // ---- 选中：同色半透明光晕 + 光晕边缘细环（在点之下合成）----
    var a_sel: f32 = 0.0;
    if (in.selected == 1u) {
        let hr = r * 2.0;
        let halo = 1.0 - smoothstep(max(hr - 0.75, 0.0), hr + 0.75, dist);
        let a_halo = halo * 0.25;
        let ring_d = abs(dist - hr);
        let a_ring = 1.0 - smoothstep(max(1.0 - 0.5, 0.0), 1.0 + 0.5, ring_d);
        a_sel = a_halo + a_ring * (1.0 - a_halo);
    }

    let a_total = a + a_sel * (1.0 - a);
    if (a_total <= 0.001) {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * a_total);
}

// ------------------------------------------------------------------
// 4. 压缩视图：圆盘底图（逆映射网格 + 旧无穷远线 + 新圆盘边界）与曲线
// ------------------------------------------------------------------
fn eval_grid_from_w(w: vec3<f32>, dw_dx: vec3<f32>, dw_dy: vec3<f32>) -> vec4<f32> {
    if (u.grid_mode == 0u) {
        return vec4<f32>(0.0);
    }
    let wz = w.z;
    let wz_safe = select(wz, select(1e-7, -1e-7, wz < 0.0), abs(wz) < 1e-7);
    let uv = w.xy / wz_safe;

    let inv_wz2 = 1.0 / max(wz * wz, 1e-12);
    let du_dx = (wz * dw_dx.x - w.x * dw_dx.z) * inv_wz2;
    let du_dy = (wz * dw_dy.x - w.x * dw_dy.z) * inv_wz2;
    let dv_dx = (wz * dw_dx.y - w.y * dw_dx.z) * inv_wz2;
    let dv_dy = (wz * dw_dy.y - w.y * dw_dy.z) * inv_wz2;

    var uv_deriv = vec2<f32>(
        length(vec2<f32>(du_dx, du_dy)),
        length(vec2<f32>(dv_dx, dv_dy))
    );

    let grad_wz_px = length(vec2<f32>(dw_dx.z, dw_dy.z));
    if (grad_wz_px > 1e-8 && abs(wz) < grad_wz_px) {
        uv_deriv = max(uv_deriv, vec2<f32>(u.major_every));
    }

    let style = eval_grid_pattern(uv, du_dx, du_dy, dv_dx, dv_dy, uv_deriv);
    return vec4<f32>(style.rgb, style.alpha);
}

@fragment
fn fs_compact_bg(in: GridVertexOut) -> @location(0) vec4<f32> {
    let radii = max(vec2<f32>(u.compact_e1.w, u.compact_e2.w), vec2<f32>(1e-6));
    let uv_disk = in.ndc / radii;
    let r2 = dot(uv_disk, uv_disk);
    let r = sqrt(r2);
    let disk_px_rad = 0.5 * min(radii.x * u.viewport_px.x, radii.y * u.viewport_px.y);
    let rim_dist_px = (r - 1.0) * disk_px_rad;

    // 圆盘边界环 + 新无穷远光晕：始终开启（不再提供开关）。
    let rim_core = 1.0 - smoothstep(0.0, 1.35, abs(rim_dist_px));
    let rim_g_w = max(u.horizon_glow_px * 0.75, 1.0);
    let rim_glow = exp(-(rim_dist_px * rim_dist_px) / (rim_g_w * rim_g_w));
    let rim_a = u.horizon_color.a * min(0.24 * rim_glow + 0.85 * rim_core, 1.0);
    let rim_rgb = u.horizon_color.rgb;

    // 圆盘外部遮罩底色（与边界环合成）
    let out_mask = smoothstep(-0.75, 0.75, rim_dist_px);
    var base_rgb = u.compact_outer_bg.rgb;
    var base_a = out_mask;

    if (r2 < 1.0) {
        let s = sqrt(max(1.0 - r2, 1e-8));
        let e1 = u.compact_e1.xyz;
        let e2 = u.compact_e2.xyz;
        let n = u.compact_normal.xyz;
        let q = uv_disk.x * e1 + uv_disk.y * e2 + s * n;

        let dq_du = e1 - (uv_disk.x / s) * n;
        let dq_dv = e2 - (uv_disk.y / s) * n;
        let du_dx_px = 2.0 / max(radii.x * u.viewport_px.x, 1.0);
        let dv_dy_px = 2.0 / max(radii.y * u.viewport_px.y, 1.0);
        let dq_dx = dq_du * du_dx_px;
        let dq_dy = dq_dv * dv_dy_px;

        // 1. 逆映射网格
        let wz = -q.z;
        let ax = u.compact_radius_grid;
        let bx = u.compact_grid_shift.x;
        let by = u.compact_grid_shift.y;
        let w = vec3<f32>(ax * q.x + bx * wz, ax * q.y + by * wz, wz);
        let dw_dx = vec3<f32>(ax * dq_dx.x - bx * dq_dx.z, ax * dq_dx.y - by * dq_dx.z, -dq_dx.z);
        let dw_dy = vec3<f32>(ax * dq_dy.x - bx * dq_dy.z, ax * dq_dy.y - by * dq_dy.z, -dq_dy.z);
        let g = eval_grid_from_w(w, dw_dx, dw_dy);

        // 2. 旧无穷远线（q.z = 0，虚线样式以区分新圆盘边界）；压缩视图的「显示灭线」由 u.show_horizon 控制
        var inf_a: f32 = 0.0;
        if (u.show_horizon == 1u) {
            let grad_qz = vec2<f32>(dq_dx.z, dq_dy.z);
            let dist_inf_px = abs(q.z) / max(length(grad_qz), 1e-6);
            let hw = max(u.horizon_line_px * 1.15, 0.75);
            let line_cov = 1.0 - smoothstep(max(hw - 0.65, 0.0), hw + 0.65, dist_inf_px);
            let dash = step(0.42, fract(atan2(q.y, q.x) * (20.0 / 6.2831853)));
            inf_a = u.compact_old_inf_color.a * line_cov * dash;
        }

        // 在圆盘内，网格、旧灭线、外部抗锯齿合成
        let inside_a = 1.0 - out_mask;
        let grid_a = g.a * inside_a;
        let old_inf_a = inf_a * inside_a * (1.0 - 0.15 * grid_a);

        // 依次按 premultiplied-like 混合到 base
        let c0_a = grid_a;
        let c0_rgb = g.rgb;
        let c1_a = old_inf_a + c0_a * (1.0 - old_inf_a);
        let c1_rgb = select(
            vec3<f32>(0.0),
            (u.compact_old_inf_color.rgb * old_inf_a + c0_rgb * c0_a * (1.0 - old_inf_a)) / max(c1_a, 1e-6),
            c1_a > 1e-5
        );

        base_a = out_mask + c1_a * (1.0 - out_mask);
        base_rgb = select(
            u.compact_outer_bg.rgb,
            (u.compact_outer_bg.rgb * out_mask + c1_rgb * c1_a * (1.0 - out_mask)) / max(base_a, 1e-6),
            base_a > 1e-5
        );
    }

    let final_a = rim_a + base_a * (1.0 - rim_a);
    if (final_a <= 0.001) {
        discard;
    }
    let final_rgb = (rim_rgb * rim_a + base_rgb * base_a * (1.0 - rim_a)) / final_a;
    return vec4<f32>(final_rgb, final_a);
}

struct CompactCurveInstanceIn {
    @location(0) quad_abc: vec3<f32>,
    @location(1) quad_def: vec3<f32>,
    @location(2) linear_xyz: vec3<f32>,
    @location(3) half_width_px: f32,
    @location(4) color: vec4<f32>,
    @location(5) stroke_seed: f32,
};

struct CompactCurveVertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
    @location(1) quad_abc: vec3<f32>,
    @location(2) quad_def: vec3<f32>,
    @location(3) linear_xyz: vec3<f32>,
    @location(4) half_width_px: f32,
    @location(5) color: vec4<f32>,
    @location(6) stroke_seed: f32,
};

@vertex
fn vs_compact_curve(@builtin(vertex_index) vid: u32, inst: CompactCurveInstanceIn) -> CompactCurveVertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    let radii = max(vec2<f32>(u.compact_e1.w, u.compact_e2.w), vec2<f32>(1e-6));
    let pad_ndc = (inst.half_width_px + 2.0) * (2.0 / max(u.viewport_px, vec2<f32>(1.0)));
    let ndc = corners[vid] * (radii + pad_ndc);

    var out: CompactCurveVertexOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.ndc = ndc;
    out.quad_abc = inst.quad_abc;
    out.quad_def = inst.quad_def;
    out.linear_xyz = inst.linear_xyz;
    out.half_width_px = inst.half_width_px;
    out.color = inst.color;
    out.stroke_seed = inst.stroke_seed;
    return out;
}

@fragment
fn fs_compact_curve(in: CompactCurveVertexOut) -> @location(0) vec4<f32> {
    let radii = max(vec2<f32>(u.compact_e1.w, u.compact_e2.w), vec2<f32>(1e-6));
    let uv_disk = in.ndc / radii;
    let r2 = dot(uv_disk, uv_disk);
    if (r2 >= 1.0) {
        discard;
    }

    let r = sqrt(r2);
    let disk_px_rad = 0.5 * min(radii.x * u.viewport_px.x, radii.y * u.viewport_px.y);
    let rim_fade = 1.0 - smoothstep(-1.0, 0.0, (r - 1.0) * disk_px_rad);

    let s = sqrt(max(1.0 - r2, 1e-8));
    let e1 = u.compact_e1.xyz;
    let e2 = u.compact_e2.xyz;
    let n = u.compact_normal.xyz;
    let q = uv_disk.x * e1 + uv_disk.y * e2 + s * n;

    let a = in.quad_abc.x;
    let b = in.quad_abc.y;
    let c = in.quad_abc.z;
    let d = in.quad_def.x;
    let e = in.quad_def.y;
    let f = in.quad_def.z;

    let q_quad = a * q.x * q.x + 2.0 * b * q.x * q.y + c * q.y * q.y
        + 2.0 * d * q.x * q.z + 2.0 * e * q.y * q.z + f * q.z * q.z;
    let val = q_quad + dot(in.linear_xyz, q);

    let grad_q = vec3<f32>(
        2.0 * (a * q.x + b * q.y + d * q.z),
        2.0 * (b * q.x + c * q.y + e * q.z),
        2.0 * (d * q.x + e * q.y + f * q.z)
    ) + in.linear_xyz;

    let dq_du = e1 - (uv_disk.x / s) * n;
    let dq_dv = e2 - (uv_disk.y / s) * n;
    let du_dx_px = 2.0 / max(radii.x * u.viewport_px.x, 1.0);
    let dv_dy_px = 2.0 / max(radii.y * u.viewport_px.y, 1.0);

    let grad_px = vec2<f32>(
        dot(grad_q, dq_du) * du_dx_px,
        dot(grad_q, dq_dv) * dv_dy_px
    );
    let sd_px = val / max(length(grad_px), 1e-6);
    let dist_px = abs(sd_px);

    var hw = in.half_width_px;
    if (dist_px > hw * 1.7 + 1.5) {
        discard;
    }
    if (u.line_style == 1u && in.stroke_seed >= 0.0) {
        let ok = abs(q.z) > 1e-4;
        let wz = -q.z;
        let safe_w = select(1.0, wz, ok);
        let p_w = vec3<f32>(
            u.compact_world.z * q.x - u.compact_world.x * q.z,
            u.compact_world.z * q.y - u.compact_world.y * q.z,
            wz
        );
        let world_xy = select(vec2<f32>(0.0), p_w.xy / safe_w, ok);
        let fw_cells = ink_compact_fw_cells(
            q,
            dq_du * du_dx_px,
            dq_dv * dv_dy_px,
            safe_w
        );
        let side = select(-1.0, 1.0, val >= 0.0);
        let rough = select(0.0, ink_rough(world_xy, in.stroke_seed, side, fw_cells), ok);
        hw = ink_half_width(hw, rough, u.pixels_per_point);
    }
    let alpha = (1.0 - smoothstep(max(hw - 0.75, 0.0), hw + 0.75, dist_px)) * rim_fade;
    if (alpha <= 0.001) {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}
