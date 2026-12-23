//! Contact sheets: several labelled renders in one image, so one tool result shows many views.
use image::{Rgba, RgbaImage, imageops};

/// 3x5 glyphs, one row per three bits, top row first.
fn glyph(c: char) -> u16 {
    match c.to_ascii_uppercase() {
        'A' => 0b010_101_111_101_101, 'B' => 0b110_101_110_101_110, 'C' => 0b011_100_100_100_011, 'D' => 0b110_101_101_101_110, 'E' => 0b111_100_110_100_111, 'F' => 0b111_100_110_100_100,
        'G' => 0b011_100_101_101_011, 'H' => 0b101_101_111_101_101, 'I' => 0b111_010_010_010_111, 'J' => 0b001_001_001_101_010, 'K' => 0b101_101_110_101_101, 'L' => 0b100_100_100_100_111,
        'M' => 0b101_111_111_101_101, 'N' => 0b110_101_101_101_101, 'O' => 0b010_101_101_101_010, 'P' => 0b110_101_110_100_100, 'Q' => 0b010_101_101_110_011, 'R' => 0b110_101_110_101_101,
        'S' => 0b011_100_010_001_110, 'T' => 0b111_010_010_010_010, 'U' => 0b101_101_101_101_111, 'V' => 0b101_101_101_101_010, 'W' => 0b101_101_111_111_101, 'X' => 0b101_101_010_101_101,
        'Y' => 0b101_101_010_010_010, 'Z' => 0b111_001_010_100_111,
        '0' => 0b111_101_101_101_111, '1' => 0b010_110_010_010_111, '2' => 0b110_001_010_100_111, '3' => 0b110_001_010_001_110, '4' => 0b101_101_111_001_001, '5' => 0b111_100_110_001_110,
        '6' => 0b011_100_111_101_111, '7' => 0b111_001_010_010_010, '8' => 0b111_101_111_101_111, '9' => 0b111_101_111_001_110,
        '.' => 0b000_000_000_000_010, '-' => 0b000_000_111_000_000, '_' => 0b000_000_000_000_111, ':' => 0b000_010_000_010_000, '/' => 0b001_001_010_100_100, '=' => 0b000_111_000_111_000,
        '%' => 0b101_001_010_100_101, '+' => 0b000_010_111_010_000, ',' => 0b000_000_000_010_100, '(' => 0b001_010_010_010_001, ')' => 0b100_010_010_010_100, '#' => 0b101_111_101_111_101,
        _ => 0,
    }
}

pub fn label(im: &mut RgbaImage, text: &str) {
    const K: u32 = 2;
    let text: String = text.chars().take((im.width() / (4 * K)).saturating_sub(2) as usize).collect();
    let (w, h) = (text.chars().count() as u32 * 4 * K + 6, 5 * K + 6);
    for y in 0..h.min(im.height()) {
        for x in 0..w.min(im.width()) {
            let p = im.get_pixel_mut(x, y);
            *p = Rgba([p[0] / 5, p[1] / 5, p[2] / 5, 255]);
        }
    }
    for (i, c) in text.chars().enumerate() {
        let g = glyph(c);
        for r in 0..5 {
            for k in 0..3 {
                if g >> (14 - r * 3 - k) & 1 == 1 {
                    for (dx, dy) in (0..K).flat_map(|a| (0..K).map(move |b| (a, b))) {
                        let (x, y) = (3 + (i as u32 * 4 + k) * K + dx, 3 + r * K + dy);
                        if x < im.width() && y < im.height() {
                            im.put_pixel(x, y, Rgba([255, 255, 255, 255]));
                        }
                    }
                }
            }
        }
    }
}

/// Arranges images in a near-square grid.
pub fn compose(mut v: Vec<(String, RgbaImage)>) -> RgbaImage {
    for (l, im) in &mut v {
        if !l.is_empty() {
            label(im, l);
        }
    }
    if v.len() == 1 {
        return v.pop().unwrap().1;
    }
    let (w, h) = v.iter().fold((1, 1), |(w, h), (_, i)| (w.max(i.width()), h.max(i.height())));
    let n = v.len() as u32;
    let cols = (1..=n).min_by_key(|c| { let r = n.div_ceil(*c); let (a, b) = (c * w, r * h); ((a as f32 / b as f32 - 1.6).abs() * 100.0) as u32 + (c * r - n) * 30 }).unwrap();
    let gap = 4;
    let mut out = RgbaImage::from_pixel(cols * (w + gap) - gap, n.div_ceil(cols) * (h + gap) - gap, Rgba([18, 18, 20, 255]));
    for (i, (_, im)) in v.iter().enumerate() {
        let i = i as u32;
        imageops::replace(&mut out, im, ((i % cols) * (w + gap)) as i64, ((i / cols) * (h + gap)) as i64);
    }
    out
}

/// JPEG for the model, shrunk if either side is longer than vision models use.
pub fn encode(im: RgbaImage) -> Vec<u8> {
    let long = im.width().max(im.height());
    let im = if long > 1568 { let k = 1568.0 / long as f32; imageops::resize(&im, (im.width() as f32 * k) as u32, (im.height() as f32 * k) as u32, imageops::FilterType::Triangle) } else { im };
    let mut out = Vec::new();
    let rgb = image::DynamicImage::ImageRgba8(im).to_rgb8();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 84).encode_image(&rgb).expect("encoding to memory");
    out
}
