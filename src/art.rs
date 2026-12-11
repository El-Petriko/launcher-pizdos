//! Cover art: dominant colour (the per-game accent of the UI).

use image::DynamicImage;

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let l = (mx + mn) / 2.0;
    let d = mx - mn;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let f = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (f(r), f(g), f(b))
}

/// Dominant vivid colour, normalised to S>=0.55, L~0.65. Greyscale -> #6f8dff.
pub fn accent(img: &DynamicImage) -> (u8, u8, u8) {
    const N: usize = 36; // 10-degree hue buckets
    let small = img.thumbnail(48, 48).to_rgb8();
    let mut score = [0.0f32; N];
    let mut sum_h = [0.0f32; N]; // hue weighted sums as unit vectors avoid wraparound
    let mut sum_c = [0.0f32; N];
    let mut sum_s = [0.0f32; N];
    let mut cnt = [0u32; N];
    for p in small.pixels() {
        let (h, s, l) = rgb_to_hsl(p[0], p[1], p[2]);
        if s < 0.25 || !(0.12..=0.92).contains(&l) {
            continue;
        }
        let i = ((h / 10.0) as usize).min(N - 1);
        score[i] += s;
        sum_h[i] += h.to_radians().sin();
        sum_c[i] += h.to_radians().cos();
        sum_s[i] += s;
        cnt[i] += 1;
    }
    let Some(best) = (0..N).filter(|&i| cnt[i] > 0).max_by(|&a, &b| score[a].total_cmp(&score[b])) else {
        return (0x6f, 0x8d, 0xff);
    };
    let h = sum_h[best].atan2(sum_c[best]).to_degrees().rem_euclid(360.0);
    let s = (sum_s[best] / cnt[best] as f32).max(0.55);
    hsl_to_rgb(h, s, 0.65)
}

/// Crops the transparent border (alpha <= 8) of a logo, so logos with and without padding size alike in the UI.
/// Fully transparent or opaque-edged images come back unchanged.
pub fn trim_alpha(img: DynamicImage) -> DynamicImage {
    let a = img.to_rgba8();
    let (w, h) = a.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in a.enumerate_pixels() {
        if p[3] > 8 {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    if x0 > x1 || (x0, y0, x1, y1) == (0, 0, w - 1, h - 1) {
        return img;
    }
    img.crop_imm(x0, y0, x1 - x0 + 1, y1 - y0 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    #[test]
    fn trims_transparent_border() {
        let img = DynamicImage::ImageRgba8(RgbaImage::from_fn(100, 60, |x, y| {
            if (20..80).contains(&x) && (10..30).contains(&y) { Rgba([255, 255, 255, 255]) } else { Rgba([0, 0, 0, 0]) }
        }));
        let t = trim_alpha(img);
        assert_eq!((t.width(), t.height()), (60, 20));
        let empty = DynamicImage::ImageRgba8(RgbaImage::new(10, 10));
        assert_eq!(trim_alpha(empty).width(), 10);
    }

    #[test]
    fn accent_red_and_grey() {
        let red = DynamicImage::ImageRgb8(RgbImage::from_fn(100, 100, |x, y| {
            if (x + y) % 7 == 0 { Rgb([128, 128, 128]) } else { Rgb([200, 20, 30]) }
        }));
        let (r, g, b) = accent(&red);
        let (h, s, l) = rgb_to_hsl(r, g, b);
        assert!(h < 15.0 || h > 345.0, "h={h}");
        assert!(s >= 0.53 && (l - 0.65).abs() < 0.03, "s={s} l={l}");
        let grey = DynamicImage::ImageRgb8(RgbImage::from_pixel(50, 50, Rgb([90, 90, 90])));
        assert_eq!(accent(&grey), (0x6f, 0x8d, 0xff));
    }
}
