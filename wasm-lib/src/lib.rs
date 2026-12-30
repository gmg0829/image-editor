use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use std::collections::VecDeque;
use std::io::Cursor;
use wasm_bindgen::prelude::*;

// ─────────────────────────────────────────────────────────────
// 图片滤镜编辑器 —— Rust 端
// 每个 #[wasm_bindgen] 函数暴露给前端 JS 调用。
// 数据流：JS 传入图片字节(Uint8Array) → Rust 解码 → 处理 → 编码 PNG → 返回字节
// ─────────────────────────────────────────────────────────────

/// 应用滤镜。`intensity` 范围 0~100（部分滤镜忽略）。
/// 返回 PNG 编码后的字节；解码失败时返回空数组。
#[wasm_bindgen]
pub fn apply_filter(bytes: &[u8], filter: &str, intensity: f32) -> Vec<u8> {
    let img = match load_image(bytes) {
        Some(i) => i,
        None => return Vec::new(),
    };
    let result = apply_filter_to_image(&img, filter, intensity);
    encode_png(&result)
}

fn load_image(bytes: &[u8]) -> Option<RgbaImage> {
    image::load_from_memory(bytes).ok().map(|i| i.to_rgba8())
}

/// 核心分发：对内存中的图像应用滤镜，返回新图像
fn apply_filter_to_image(img: &RgbaImage, filter: &str, intensity: f32) -> RgbaImage {
    match filter {
        // 基础调色
        "grayscale" => grayscale(img),
        "invert" => invert(img),
        "sepia" => sepia(img),
        "brightness" => brightness(img, intensity),
        "contrast" => contrast(img, intensity),
        "saturation" => saturation(img, intensity),
        "temperature" => temperature(img, intensity),
        "hue" => hue_rotate(img, intensity),
        // 模糊与锐化
        "blur" => blur(img, intensity),
        "gaussian_blur" => gaussian_blur(img, intensity),
        "sharpen" => sharpen(img, intensity),
        "edges" => edges(img),
        // 艺术效果
        "oil" => oil_paint(img, intensity),
        "cartoon" => cartoon(img),
        "sketch" => sketch(img),
        "pixelate" => pixelate(img, intensity),
        "mosaic" => mosaic(img, intensity),
        "halftone" => halftone(img, intensity),
        "vignette" => vignette(img, intensity),
        "noise" => noise(img, intensity),
        // 几何变换
        "rotate90" => rotate90(img),
        "mirror_h" => mirror_h(img),
        "mirror_v" => mirror_v(img),
        _ => img.clone(),
    }
}

fn encode_png(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    let dyn_img = DynamicImage::ImageRgba8(img.clone());
    dyn_img
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .expect("PNG 编码失败");
    out
}

// ─────────────────────────────────────────────────────────────
// 编辑能力：裁剪 / 任意角度旋转 / 局部马赛克 / 局部滤镜画笔
// ─────────────────────────────────────────────────────────────

/// 裁剪：截取 (x, y, w, h) 区域
#[wasm_bindgen]
pub fn crop(bytes: &[u8], x: u32, y: u32, w: u32, h: u32) -> Vec<u8> {
    let img = match load_image(bytes) {
        Some(i) => i,
        None => return Vec::new(),
    };
    let (iw, ih) = img.dimensions();
    let x = x.min(iw);
    let y = y.min(ih);
    let w = w.min(iw - x).max(1);
    let h = h.min(ih - y).max(1);
    let result = image::imageops::crop_imm(&img, x, y, w, h).to_image();
    encode_png(&result)
}

/// 任意角度旋转（双线性插值，露出的角为透明）
#[wasm_bindgen]
pub fn rotate(bytes: &[u8], degrees: f32) -> Vec<u8> {
    let img = match load_image(bytes) {
        Some(i) => i,
        None => return Vec::new(),
    };
    encode_png(&rotate_image(&img, degrees))
}

fn rotate_image(img: &RgbaImage, degrees: f32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let rad = degrees.to_radians();
    let (sin, cos) = rad.sin_cos();
    // 尺寸用 f64 计算，避免 f32 浮点误差导致 ceil 多出 1 像素
    let rad64 = (degrees as f64).to_radians();
    let (sin64, cos64) = rad64.sin_cos();
    let nw = (w as f64 * cos64.abs() + h as f64 * sin64.abs()).ceil() as u32;
    let nh = (w as f64 * sin64.abs() + h as f64 * cos64.abs()).ceil() as u32;
    let mut out = RgbaImage::new(nw, nh);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (ncx, ncy) = (nw as f32 / 2.0, nh as f32 / 2.0);
    for y in 0..nh {
        for x in 0..nw {
            let dx = x as f32 - ncx;
            let dy = y as f32 - ncy;
            let sx = dx * cos + dy * sin + cx;
            let sy = -dx * sin + dy * cos + cy;
            out.put_pixel(x, y, sample_bilinear(img, sx, sy));
        }
    }
    out
}

fn sample_bilinear(img: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let (w, h) = img.dimensions();
    if x < 0.0 || y < 0.0 || x >= w as f32 - 1.0 || y >= h as f32 - 1.0 {
        return Rgba([0, 0, 0, 0]);
    }
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let p00 = img.get_pixel(x0, y0);
    let p10 = img.get_pixel(x1, y0);
    let p01 = img.get_pixel(x0, y1);
    let p11 = img.get_pixel(x1, y1);
    let mut out = [0u8; 4];
    for c in 0..4 {
        let top = p00[c] as f32 * (1.0 - fx) + p10[c] as f32 * fx;
        let bottom = p01[c] as f32 * (1.0 - fx) + p11[c] as f32 * fx;
        out[c] = (top * (1.0 - fy) + bottom * fy) as u8;
    }
    Rgba(out)
}

/// 局部马赛克：只对 (x, y, w, h) 区域打码
#[wasm_bindgen]
pub fn mosaic_region(bytes: &[u8], x: u32, y: u32, w: u32, h: u32, block: u32) -> Vec<u8> {
    let img = match load_image(bytes) {
        Some(i) => i,
        None => return Vec::new(),
    };
    let (iw, ih) = img.dimensions();
    let x = x.min(iw);
    let y = y.min(ih);
    let w = w.min(iw - x);
    let h = h.min(ih - y);
    if w == 0 || h == 0 {
        return encode_png(&img);
    }
    let mut out = img.clone();
    let block = block.max(1);
    for by in (y..y + h).step_by(block as usize) {
        for bx in (x..x + w).step_by(block as usize) {
            let mut sum = [0u64; 4];
            let mut n = 0u64;
            for yy in by..(by + block).min(y + h) {
                for xx in bx..(bx + block).min(x + w) {
                    let p = img.get_pixel(xx, yy);
                    for c in 0..4 {
                        sum[c] += p[c] as u64;
                    }
                    n += 1;
                }
            }
            let avg = [
                (sum[0] / n) as u8,
                (sum[1] / n) as u8,
                (sum[2] / n) as u8,
                (sum[3] / n) as u8,
            ];
            for yy in by..(by + block).min(y + h) {
                for xx in bx..(bx + block).min(x + w) {
                    out.put_pixel(xx, yy, Rgba(avg));
                }
            }
        }
    }
    encode_png(&out)
}

/// 局部滤镜画笔：对笔画覆盖区域应用指定滤镜
#[wasm_bindgen]
pub fn brush(
    bytes: &[u8],
    filter: &str,
    intensity: f32,
    xs: Vec<u32>,
    ys: Vec<u32>,
    radius: u32,
) -> Vec<u8> {
    let img = match load_image(bytes) {
        Some(i) => i,
        None => return Vec::new(),
    };
    if xs.is_empty() {
        return encode_png(&img);
    }
    let filtered = apply_filter_to_image(&img, filter, intensity);
    let (w, h) = img.dimensions();
    let mask = build_mask(w, h, &xs, &ys, radius);
    let mut out = img.clone();
    for y in 0..h {
        for x in 0..w {
            if mask[(y * w + x) as usize] {
                out.put_pixel(x, y, *filtered.get_pixel(x, y));
            }
        }
    }
    encode_png(&out)
}

/// 由笔画点 + 半径构建布尔掩码
fn build_mask(w: u32, h: u32, xs: &[u32], ys: &[u32], radius: u32) -> Vec<bool> {
    let mut mask = vec![false; (w * h) as usize];
    let r = radius.max(1) as i64;
    let r2 = r * r;
    for (&px, &py) in xs.iter().zip(ys.iter()) {
        let cx = px as i64;
        let cy = py as i64;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r2 {
                    let x = cx + dx;
                    let y = cy + dy;
                    if x >= 0 && y >= 0 && x < w as i64 && y < h as i64 {
                        mask[(y * w as i64 + x) as usize] = true;
                    }
                }
            }
        }
    }
    mask
}

// ─────────────────────────────────────────────────────────────
// 换底（证件照换背景色）
// 原理：采样背景色 → 从边界连通填充 → 软边缘替换成新底色
// ─────────────────────────────────────────────────────────────

/// 换背景色。`tolerance` 越大，越多颜色被判定为背景。
/// 适用于证件照等纯色背景照片。
#[wasm_bindgen]
pub fn replace_background(bytes: &[u8], r: u8, g: u8, b: u8, tolerance: f32) -> Vec<u8> {
    let img = match load_image(bytes) {
        Some(i) => i,
        None => return Vec::new(),
    };
    let bg = sample_background(&img);
    let mask = flood_background(&img, &bg, tolerance);
    let result = apply_new_background(&img, &mask, &bg, [r, g, b], tolerance);
    encode_png(&result)
}

/// 从上方两角采样背景主色（取中位数，抗干扰）。
/// 证件照下半部分通常是人像，所以只采上角。
fn sample_background(img: &RgbaImage) -> [f32; 3] {
    let (w, h) = img.dimensions();
    let cw = (w / 10).max(1);
    let ch = (h / 10).max(1);
    let mut samples: Vec<[f32; 3]> = Vec::new();
    for x0 in [0, w.saturating_sub(cw)] {
        for dy in 0..ch {
            for dx in 0..cw {
                let p = img.get_pixel(x0 + dx, dy);
                samples.push([p[0] as f32, p[1] as f32, p[2] as f32]);
            }
        }
    }
    let mid = samples.len() / 2;
    let median = |c: usize| {
        let mut v: Vec<f32> = samples.iter().map(|s| s[c]).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[mid]
    };
    [median(0), median(1), median(2)]
}

fn color_dist(p: &Rgba<u8>, bg: &[f32; 3]) -> f32 {
    ((p[0] as f32 - bg[0]).powi(2) + (p[1] as f32 - bg[1]).powi(2) + (p[2] as f32 - bg[2]).powi(2))
        .sqrt()
}

/// 从上边 + 左右边开始连通填充（BFS），标记与背景色相近的相连区域。
/// 不从底边开始，避免误删与背景同色的衣服。
fn flood_background(img: &RgbaImage, bg: &[f32; 3], tolerance: f32) -> Vec<bool> {
    let (w, h) = img.dimensions();
    let mut is_bg = vec![false; (w * h) as usize];
    let mut queue: VecDeque<(u32, u32)> = VecDeque::new();

    // 种子：上边
    for x in 0..w {
        if color_dist(img.get_pixel(x, 0), bg) < tolerance {
            is_bg[x as usize] = true;
            queue.push_back((x, 0));
        }
    }
    // 种子：左右边
    for y in 0..h {
        for x in [0, w - 1] {
            let idx = (y * w + x) as usize;
            if !is_bg[idx] && color_dist(img.get_pixel(x, y), bg) < tolerance {
                is_bg[idx] = true;
                queue.push_back((x, y));
            }
        }
    }

    // BFS 连通填充
    while let Some((x, y)) = queue.pop_front() {
        for (dx, dy) in [(1i64, 0), (-1, 0), (0, 1), (0, -1)] {
            let nx = x as i64 + dx;
            let ny = y as i64 + dy;
            if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                continue;
            }
            let (nx, ny) = (nx as u32, ny as u32);
            let idx = (ny * w + nx) as usize;
            if !is_bg[idx] && color_dist(img.get_pixel(nx, ny), bg) < tolerance {
                is_bg[idx] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    is_bg
}

/// 把背景区域替换成新底色，边缘按颜色距离做软过渡
fn apply_new_background(
    img: &RgbaImage,
    mask: &[bool],
    bg: &[f32; 3],
    new_color: [u8; 3],
    tolerance: f32,
) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = img.clone();
    for y in 0..h {
        for x in 0..w {
            if !mask[(y * w + x) as usize] {
                continue;
            }
            let p = img.get_pixel(x, y);
            let d = color_dist(p, bg);
            // 越接近背景色越完全替换，边界处部分混合（软边缘）
            let alpha = 1.0 - smoothstep(0.7 * tolerance, tolerance, d);
            let blend = |orig: u8, new: u8| (orig as f32 * (1.0 - alpha) + new as f32 * alpha) as u8;
            out.put_pixel(
                x,
                y,
                Rgba([
                    blend(p[0], new_color[0]),
                    blend(p[1], new_color[1]),
                    blend(p[2], new_color[2]),
                    p[3],
                ]),
            );
        }
    }
    out
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ─────────────────────────────────────────────────────────────
// 基础滤镜
// ─────────────────────────────────────────────────────────────

fn grayscale(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) as u8;
        out.put_pixel(x, y, Rgba([l, l, l, p[3]]));
    }
    out
}

fn invert(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        out.put_pixel(x, y, Rgba([255 - p[0], 255 - p[1], 255 - p[2], p[3]]));
    }
    out
}

fn sepia(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
        out.put_pixel(
            x,
            y,
            Rgba([
                (0.393 * r + 0.769 * g + 0.189 * b).min(255.0) as u8,
                (0.349 * r + 0.686 * g + 0.168 * b).min(255.0) as u8,
                (0.272 * r + 0.534 * g + 0.131 * b).min(255.0) as u8,
                p[3],
            ]),
        );
    }
    out
}

// 亮度：50 为中性，0~100 映射到 -128~+128
fn brightness(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let offset = ((intensity - 50.0) / 50.0 * 128.0) as i32;
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let adj = |v: u8| (v as i32 + offset).clamp(0, 255) as u8;
        out.put_pixel(x, y, Rgba([adj(p[0]), adj(p[1]), adj(p[2]), p[3]]));
    }
    out
}

// 对比度：50 为中性，0~100 映射到系数 0~2
fn contrast(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let factor = intensity / 50.0;
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let adj = |v: u8| (((v as f32 - 128.0) * factor + 128.0).clamp(0.0, 255.0)) as u8;
        out.put_pixel(x, y, Rgba([adj(p[0]), adj(p[1]), adj(p[2]), p[3]]));
    }
    out
}

// ─────────────────────────────────────────────────────────────
// 卷积类滤镜（模糊 / 锐化 / 边缘检测）
// ─────────────────────────────────────────────────────────────

fn blur(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let radius = (1.0 + intensity / 100.0 * 12.0) as i64;
    box_blur(img, radius.max(1))
}

/// 可分离盒式模糊：先水平后垂直，O(w*h) 复杂度，与半径无关
fn box_blur(img: &RgbaImage, radius: i64) -> RgbaImage {
    let (w, h) = img.dimensions();
    let r = radius.max(1);
    let mut tmp = RgbaImage::new(w, h);

    // 水平方向
    for y in 0..h {
        let mut sum = [0i64; 4];
        for x in 0..w {
            let xr = (x as i64 + r).min(w as i64 - 1) as u32;
            let pr = img.get_pixel(xr, y);
            for c in 0..4 {
                sum[c] += pr[c] as i64;
            }
            if x as i64 - r - 1 >= 0 {
                let pl = img.get_pixel((x as i64 - r - 1) as u32, y);
                for c in 0..4 {
                    sum[c] -= pl[c] as i64;
                }
            }
            let win = (x as i64 + r).min(w as i64 - 1) - (x as i64 - r).max(0) + 1;
            tmp.put_pixel(
                x,
                y,
                Rgba([
                    (sum[0] / win) as u8,
                    (sum[1] / win) as u8,
                    (sum[2] / win) as u8,
                    (sum[3] / win) as u8,
                ]),
            );
        }
    }

    // 垂直方向
    let mut out = RgbaImage::new(w, h);
    for x in 0..w {
        let mut sum = [0i64; 4];
        for y in 0..h {
            let yr = (y as i64 + r).min(h as i64 - 1) as u32;
            let pr = tmp.get_pixel(x, yr);
            for c in 0..4 {
                sum[c] += pr[c] as i64;
            }
            if y as i64 - r - 1 >= 0 {
                let pl = tmp.get_pixel(x, (y as i64 - r - 1) as u32);
                for c in 0..4 {
                    sum[c] -= pl[c] as i64;
                }
            }
            let win = (y as i64 + r).min(h as i64 - 1) - (y as i64 - r).max(0) + 1;
            out.put_pixel(
                x,
                y,
                Rgba([
                    (sum[0] / win) as u8,
                    (sum[1] / win) as u8,
                    (sum[2] / win) as u8,
                    (sum[3] / win) as u8,
                ]),
            );
        }
    }
    out
}

fn sharpen(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let s = intensity / 100.0; // 0~1
    let center = 1.0 + 4.0 * s;
    let side = -s;
    let kernel = [side, side, side, side, center, side, side, side, side];
    convolve(img, &kernel)
}

/// 通用 3×3 卷积
fn convolve(img: &RgbaImage, kernel: &[f32; 9]) -> RgbaImage {
    let (w, h) = img.dimensions();
    let (wi, hi) = (w as i32, h as i32);
    let mut out = RgbaImage::new(w, h);
    for y in 0..hi {
        for x in 0..wi {
            let mut acc = [0.0f32; 4];
            for ky in -1..=1 {
                for kx in -1..=1 {
                    let sx = (x + kx).clamp(0, wi - 1) as u32;
                    let sy = (y + ky).clamp(0, hi - 1) as u32;
                    let p = img.get_pixel(sx, sy);
                    let k = kernel[((ky + 1) * 3 + (kx + 1)) as usize];
                    for c in 0..4 {
                        acc[c] += p[c] as f32 * k;
                    }
                }
            }
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    acc[0].clamp(0.0, 255.0) as u8,
                    acc[1].clamp(0.0, 255.0) as u8,
                    acc[2].clamp(0.0, 255.0) as u8,
                    acc[3].clamp(0.0, 255.0) as u8,
                ]),
            );
        }
    }
    out
}

/// Sobel 边缘检测
fn edges(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let (wi, hi) = (w as i32, h as i32);
    let gray = grayscale(img);
    let gx_k = [-1.0, 0.0, 1.0, -2.0, 0.0, 2.0, -1.0, 0.0, 1.0];
    let gy_k = [-1.0, -2.0, -1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 1.0];
    let mut out = RgbaImage::new(w, h);

    for y in 0..hi {
        for x in 0..wi {
            let mut gx = 0.0f32;
            let mut gy = 0.0f32;
            for ky in -1..=1 {
                for kx in -1..=1 {
                    let sx = (x + kx).clamp(0, wi - 1) as u32;
                    let sy = (y + ky).clamp(0, hi - 1) as u32;
                    let l = gray.get_pixel(sx, sy)[0] as f32;
                    let idx = ((ky + 1) * 3 + (kx + 1)) as usize;
                    gx += l * gx_k[idx];
                    gy += l * gy_k[idx];
                }
            }
            let mag = (gx * gx + gy * gy).sqrt().clamp(0.0, 255.0) as u8;
            out.put_pixel(x as u32, y as u32, Rgba([mag, mag, mag, 255]));
        }
    }
    out
}

// ─────────────────────────────────────────────────────────────
// 艺术滤镜（油画 / 卡通化 / 像素化 / 马赛克）
// ─────────────────────────────────────────────────────────────

/// 油画效果：邻域内找出现频率最高的亮度等级，用该等级像素的平均色
fn oil_paint(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let radius = (1.0 + intensity / 100.0 * 4.0) as i32;
    let levels = 8;
    let (w, h) = img.dimensions();
    let (wi, hi) = (w as i32, h as i32);
    let mut out = RgbaImage::new(w, h);

    for y in 0..hi {
        for x in 0..wi {
            // (count, r_sum, g_sum, b_sum)
            let mut buckets = vec![(0u32, 0u32, 0u32, 0u32); levels];
            for ky in -radius..=radius {
                for kx in -radius..=radius {
                    let sx = (x + kx).clamp(0, wi - 1) as u32;
                    let sy = (y + ky).clamp(0, hi - 1) as u32;
                    let p = img.get_pixel(sx, sy);
                    let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
                        as u32;
                    let b = (l * levels as u32 / 256).min(levels as u32 - 1) as usize;
                    buckets[b].0 += 1;
                    buckets[b].1 += p[0] as u32;
                    buckets[b].2 += p[1] as u32;
                    buckets[b].3 += p[2] as u32;
                }
            }
            let best = buckets.iter().max_by_key(|b| b.0).unwrap();
            let n = best.0.max(1);
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    (best.1 / n) as u8,
                    (best.2 / n) as u8,
                    (best.3 / n) as u8,
                    255,
                ]),
            );
        }
    }
    out
}

/// 卡通化：颜色量化（减少色阶）+ 边缘叠加
fn cartoon(img: &RgbaImage) -> RgbaImage {
    let mut out = img.clone();

    // 1. 颜色量化：每通道降到 4 级
    let levels = 4.0;
    let step = 256.0 / levels;
    for p in out.pixels_mut() {
        for c in 0..3 {
            let v = p[c] as f32 / step;
            p[c] = (v.floor() * step) as u8;
        }
    }

    // 2. 边缘处画深色描边
    let edge_map = edges(img);
    for (x, y, p) in out.enumerate_pixels_mut() {
        if edge_map.get_pixel(x, y)[0] > 60 {
            let k = 0.3;
            p[0] = (p[0] as f32 * k) as u8;
            p[1] = (p[1] as f32 * k) as u8;
            p[2] = (p[2] as f32 * k) as u8;
        }
    }
    out
}

/// 像素化：按块平均颜色（块大小 2~32）
fn pixelate(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let block = (2.0 + intensity / 100.0 * 30.0).max(1.0) as u32;
    pixelate_block(img, block)
}

/// 马赛克：更大的块 + 瓷砖网格线
fn mosaic(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let block = (4.0 + intensity / 100.0 * 40.0).max(2.0) as u32;
    let mut out = pixelate_block(img, block);

    // 画网格线
    let (w, h) = out.dimensions();
    let grid = Rgba([30, 30, 30, 255]);
    for y in (0..h).step_by(block as usize) {
        for x in 0..w {
            out.put_pixel(x, y, grid);
        }
    }
    for x in (0..w).step_by(block as usize) {
        for y in 0..h {
            out.put_pixel(x, y, grid);
        }
    }
    out
}

// ─────────────────────────────────────────────────────────────
// 新增滤镜：高斯模糊 / 素描 / 色温 / 饱和度 / 色相 / 晕影 / 噪点 /
//           半色调 / 旋转 / 镜像
// ─────────────────────────────────────────────────────────────

/// 高斯模糊（比盒式模糊质量更高，边缘更自然）
fn gaussian_blur(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let sigma = 0.5 + intensity / 100.0 * 10.0;
    gaussian_blur_sigma(img, sigma)
}

fn gaussian_blur_sigma(img: &RgbaImage, sigma: f32) -> RgbaImage {
    separable_blur(img, &gaussian_kernel(sigma))
}

fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    let radius = (sigma * 3.0).ceil() as usize;
    let mut k = vec![0.0f32; radius * 2 + 1];
    let mut sum = 0.0;
    for (i, v) in k.iter_mut().enumerate() {
        let x = i as i32 - radius as i32;
        let g = (-(x * x) as f32 / (2.0 * sigma * sigma)).exp();
        *v = g;
        sum += g;
    }
    for v in &mut k {
        *v /= sum;
    }
    k
}

/// 可分离卷积：先水平后垂直，O((w+h)·k) 复杂度
fn separable_blur(img: &RgbaImage, kernel: &[f32]) -> RgbaImage {
    let (w, h) = img.dimensions();
    let radius = (kernel.len() / 2) as i32;
    let mut tmp = RgbaImage::new(w, h);

    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (i, k) in kernel.iter().enumerate() {
                let sx = (x as i32 + i as i32 - radius).clamp(0, w as i32 - 1) as u32;
                let p = img.get_pixel(sx, y);
                for c in 0..4 {
                    acc[c] += p[c] as f32 * k;
                }
            }
            tmp.put_pixel(
                x,
                y,
                Rgba([
                    acc[0] as u8, acc[1] as u8, acc[2] as u8, acc[3] as u8,
                ]),
            );
        }
    }

    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (i, k) in kernel.iter().enumerate() {
                let sy = (y as i32 + i as i32 - radius).clamp(0, h as i32 - 1) as u32;
                let p = tmp.get_pixel(x, sy);
                for c in 0..4 {
                    acc[c] += p[c] as f32 * k;
                }
            }
            out.put_pixel(
                x,
                y,
                Rgba([
                    acc[0] as u8, acc[1] as u8, acc[2] as u8, acc[3] as u8,
                ]),
            );
        }
    }
    out
}

/// 铅笔素描：灰度 → 反相 → 高斯模糊 → 颜色减淡混合
fn sketch(img: &RgbaImage) -> RgbaImage {
    let gray = grayscale(img);
    let inverted = invert(&gray);
    let blurred = gaussian_blur_sigma(&inverted, 5.0);
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let base = gray.get_pixel(x, y)[0] as f32;
            let blend = blurred.get_pixel(x, y)[0] as f32;
            let denom = 255.0 - blend;
            let v = if denom < 1.0 {
                255.0
            } else {
                (base * 255.0 / denom).min(255.0)
            };
            out.put_pixel(x, y, Rgba([v as u8, v as u8, v as u8, 255]));
        }
    }
    out
}

/// 饱和度：50 为中性，0~100 映射到系数 0~2
fn saturation(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let s = intensity / 50.0;
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let gray = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
        let adj = |v: u8| (gray + (v as f32 - gray) * s).clamp(0.0, 255.0) as u8;
        out.put_pixel(x, y, Rgba([adj(p[0]), adj(p[1]), adj(p[2]), p[3]]));
    }
    out
}

/// 色温：50 为中性，偏暖（加红减蓝）/ 偏冷（减红加蓝）
fn temperature(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let t = (intensity - 50.0) / 50.0;
    let r_off = (30.0 * t) as i32;
    let b_off = (-30.0 * t) as i32;
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        out.put_pixel(
            x,
            y,
            Rgba([
                (p[0] as i32 + r_off).clamp(0, 255) as u8,
                p[1],
                (p[2] as i32 + b_off).clamp(0, 255) as u8,
                p[3],
            ]),
        );
    }
    out
}

/// 色相旋转：0~100 映射到 0~360°
fn hue_rotate(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let deg = intensity / 100.0 * 360.0;
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let (hue, sat, lig) = rgb_to_hsl(p[0], p[1], p[2]);
        let (r, g, b) = hsl_to_rgb((hue + deg) % 360.0, sat, lig);
        out.put_pixel(x, y, Rgba([r, g, b, p[3]]));
    }
    out
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let r = r as f32 / 255.0;
    let g = g as f32 / 255.0;
    let b = b as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let h = h / 360.0;
    if s == 0.0 {
        let v = (l * 255.0) as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let r = hue_to_rgb(p, q, h + 1.0 / 3.0);
    let g = hue_to_rgb(p, q, h);
    let b = hue_to_rgb(p, q, h - 1.0 / 3.0);
    ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 1.0 / 2.0 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

/// 晕影：四周压暗，中心保持
fn vignette(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let strength = intensity / 100.0;
    let (w, h) = img.dimensions();
    let mut out = img.clone();
    let cx = w as f32 / 2.0;
    let cy = h as f32 / 2.0;
    let max_d = (cx * cx + cy * cy).sqrt();
    for (x, y, p) in out.enumerate_pixels_mut() {
        let dx = x as f32 - cx;
        let dy = y as f32 - cy;
        let d = (dx * dx + dy * dy).sqrt() / max_d;
        let factor = 1.0 - strength * d * d;
        for c in 0..3 {
            p[c] = (p[c] as f32 * factor).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// 噪点 / 胶片颗粒（确定性哈希噪声）
fn noise(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let amount = intensity / 100.0 * 60.0;
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels() {
        let d = (hash_noise(x, y) - 0.5) * amount;
        out.put_pixel(
            x,
            y,
            Rgba([
                (p[0] as f32 + d).clamp(0.0, 255.0) as u8,
                (p[1] as f32 + d).clamp(0.0, 255.0) as u8,
                (p[2] as f32 + d).clamp(0.0, 255.0) as u8,
                p[3],
            ]),
        );
    }
    out
}

fn hash_noise(x: u32, y: u32) -> f32 {
    let mut h = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    h as f32 / u32::MAX as f32
}

/// 半色调：报纸网点效果，暗区网点更大
fn halftone(img: &RgbaImage, intensity: f32) -> RgbaImage {
    let spacing = (4.0 + intensity / 100.0 * 12.0) as i32;
    let gray = grayscale(img);
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]));
    let radius_max = spacing as f32 * 0.5;

    for by in (0..h).step_by(spacing as usize) {
        for bx in (0..w).step_by(spacing as usize) {
            let mut sum = 0u64;
            let mut n = 0u64;
            for y in by..(by + spacing as u32).min(h) {
                for x in bx..(bx + spacing as u32).min(w) {
                    sum += gray.get_pixel(x, y)[0] as u64;
                    n += 1;
                }
            }
            let avg = (sum / n) as f32 / 255.0;
            let radius = (1.0 - avg) * radius_max * 0.9;
            let cx = bx as f32 + spacing as f32 / 2.0;
            let cy = by as f32 + spacing as f32 / 2.0;
            let r2 = radius * radius;
            let ri = radius.ceil() as i32;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    if (dx * dx + dy * dy) as f32 <= r2 {
                        let px = cx as i32 + dx;
                        let py = cy as i32 + dy;
                        if px >= 0 && py >= 0 && px < w as i32 && py < h as i32 {
                            out.put_pixel(px as u32, py as u32, Rgba([0, 0, 0, 255]));
                        }
                    }
                }
            }
        }
    }
    out
}

// ─────────────────────────────────────────────────────────────
// 几何变换
// ─────────────────────────────────────────────────────────────

/// 顺时针旋转 90°（宽高互换）
fn rotate90(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(h, w);
    for y in 0..h {
        for x in 0..w {
            out.put_pixel(h - 1 - y, x, *img.get_pixel(x, y));
        }
    }
    out
}

/// 水平镜像
fn mirror_h(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            out.put_pixel(w - 1 - x, y, *img.get_pixel(x, y));
        }
    }
    out
}

/// 垂直镜像
fn mirror_v(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            out.put_pixel(x, h - 1 - y, *img.get_pixel(x, y));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_png() -> Vec<u8> {
        let mut img = RgbaImage::new(2, 2);
        img.put_pixel(0, 0, Rgba([255, 0, 0, 255])); // 红
        img.put_pixel(1, 0, Rgba([0, 255, 0, 255])); // 绿
        img.put_pixel(0, 1, Rgba([0, 0, 255, 255])); // 蓝
        img.put_pixel(1, 1, Rgba([255, 255, 255, 255])); // 白
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    fn decode(bytes: &[u8]) -> RgbaImage {
        image::load_from_memory(bytes).unwrap().to_rgba8()
    }

    #[test]
    fn test_grayscale() {
        let out = apply_filter(&make_png(), "grayscale", 50.0);
        let img = decode(&out);
        let p = img.get_pixel(0, 0);
        assert_eq!(p[0], p[1]);
        assert_eq!(p[1], p[2]); // 灰度三通道相等
        assert_eq!(p[0], 76); // 0.299*255 ≈ 76
    }

    #[test]
    fn test_invert() {
        let img = decode(&apply_filter(&make_png(), "invert", 50.0));
        let w = img.get_pixel(1, 1); // 白 -> 黑
        assert_eq!([w[0], w[1], w[2]], [0, 0, 0]);
        let r = img.get_pixel(0, 0); // 红 -> 青
        assert_eq!([r[0], r[1], r[2]], [0, 255, 255]);
    }

    #[test]
    fn test_all_filters_return_valid_png() {
        let bytes = make_png();
        for f in [
            "grayscale", "invert", "sepia", "brightness", "contrast", "saturation",
            "temperature", "hue", "blur", "gaussian_blur", "sharpen", "edges", "oil",
            "cartoon", "sketch", "pixelate", "mosaic", "halftone", "vignette", "noise",
            "rotate90", "mirror_h", "mirror_v",
        ] {
            let out = apply_filter(&bytes, f, 50.0);
            assert!(!out.is_empty(), "滤镜 {} 返回空", f);
            assert_eq!(&out[..8], b"\x89PNG\r\n\x1a\n", "滤镜 {} 输出不是 PNG", f);
        }
    }

    #[test]
    fn test_hue_rotate() {
        // 纯红 (0,255,0 色相=0°) 旋转 120° 应变绿
        let mut img = RgbaImage::new(1, 1);
        img.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        let out = apply_filter(&make_single_png(&img), "hue", 33.33); // 33.33% -> 120°
        let decoded = decode(&out);
        let p = decoded.get_pixel(0, 0);
        assert!(p[1] > 200, "旋转 120° 后绿色通道应变大，实际 {:?}", p);
        assert!(p[0] < 50, "红色通道应变小，实际 {:?}", p);
    }

    #[test]
    fn test_rotate90_swaps_dimensions() {
        // 2x3 图旋转 90° 后应为 3x2
        let img = RgbaImage::new(2, 3);
        let out = apply_filter(&make_single_png(&img), "rotate90", 50.0);
        let rotated = decode(&out);
        assert_eq!(rotated.dimensions(), (3, 2));
    }

    #[test]
    fn test_crop() {
        let img = RgbaImage::new(4, 4);
        let out = crop(&make_single_png(&img), 1, 1, 2, 2);
        assert_eq!(decode(&out).dimensions(), (2, 2));
    }

    #[test]
    fn test_rotate_arbitrary_90() {
        let img = RgbaImage::new(2, 3);
        let out = rotate(&make_single_png(&img), 90.0);
        assert_eq!(decode(&out).dimensions(), (3, 2));
    }

    #[test]
    fn test_mosaic_region_keeps_dimensions() {
        let img = RgbaImage::new(10, 10);
        let out = mosaic_region(&make_single_png(&img), 2, 2, 4, 4, 3);
        assert_eq!(decode(&out).dimensions(), (10, 10));
    }

    #[test]
    fn test_brush_applies_filter_locally() {
        let mut img = RgbaImage::new(20, 20);
        for (_, _, p) in img.enumerate_pixels_mut() {
            *p = Rgba([255, 0, 0, 255]); // 全红
        }
        let out = brush(
            &make_single_png(&img),
            "grayscale",
            50.0,
            vec![10],
            vec![10],
            5,
        );
        let result = decode(&out);
        // 中心点应变灰（三通道相等）
        let center = result.get_pixel(10, 10);
        assert_eq!(center[0], center[1]);
        assert_eq!(center[1], center[2]);
        // 角落点应保持红色
        let corner = result.get_pixel(0, 0);
        assert_eq!([corner[0], corner[1], corner[2]], [255, 0, 0]);
    }

    #[test]
    fn test_replace_background() {
        let mut img = RgbaImage::new(40, 40);
        for (_, _, p) in img.enumerate_pixels_mut() {
            *p = Rgba([255, 255, 255, 255]); // 白色背景
        }
        for y in 15..25 {
            for x in 15..25 {
                img.put_pixel(x, y, Rgba([200, 0, 0, 255])); // 中间红色方块（前景）
            }
        }
        // 换成蓝色底
        let out = replace_background(&make_single_png(&img), 0, 0, 255, 30.0);
        let result = decode(&out);
        // 角落（背景）应变蓝
        let corner = result.get_pixel(0, 0);
        assert_eq!([corner[0], corner[1], corner[2]], [0, 0, 255]);
        // 中心（前景）应保持红
        let center = result.get_pixel(20, 20);
        assert_eq!([center[0], center[1], center[2]], [200, 0, 0]);
    }
}

#[cfg(test)]
fn make_single_png(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
    out
}

fn pixelate_block(img: &RgbaImage, block: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    let b = block.max(1);

    for by in (0..h).step_by(b as usize) {
        for bx in (0..w).step_by(b as usize) {
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for y in by..(by + b).min(h) {
                for x in bx..(bx + b).min(w) {
                    let p = img.get_pixel(x, y);
                    for c in 0..4 {
                        sum[c] += p[c] as u64;
                    }
                    count += 1;
                }
            }
            let avg = [
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
                (sum[3] / count) as u8,
            ];
            for y in by..(by + b).min(h) {
                for x in bx..(bx + b).min(w) {
                    out.put_pixel(x, y, Rgba(avg));
                }
            }
        }
    }
    out
}
