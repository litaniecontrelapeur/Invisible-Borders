//! GitHub Octicons mark-github-24.svg, cubic control points and endpoints
//! in thousandths of a viewBox unit. See OCTICONS-LICENSE.txt.
use ab_glyph_rasterizer::{point, Rasterizer};
use eframe::egui::{Color32, ColorImage, IconData};
const MARK: &[[i16; 6]] = &[
    [7261, 16924, 5172, 14791, 5172, 12028],
    [5172, 10905, 5576, 9692, 6250, 8884],
    [5958, 8143, 6003, 6570, 6340, 5919],
    [7238, 5807, 8451, 6279, 9170, 6929],
    [10023, 6660, 10922, 6525, 12023, 6525],
    [13123, 6525, 14022, 6660, 14830, 6907],
    [15526, 6278, 16762, 5807, 17660, 5919],
    [17975, 6525, 18020, 8098, 17727, 8861],
    [18447, 9715, 18828, 10861, 18828, 12028],
    [18828, 14791, 16739, 16880, 13730, 17262],
    [14493, 17756, 15010, 18834, 15010, 20069],
    [15010, 20069, 15010, 22405, 15010, 22405],
    [15010, 23079, 15571, 23461, 16245, 23191],
    [20311, 21641, 23500, 17576, 23500, 12545],
    [23500, 6188, 18334, 1000, 11978, 1000],
    [5620, 1000, 500, 6188, 500, 12545],
    [500, 17531, 3667, 21665, 7935, 23214],
    [8541, 23439, 9125, 23034, 9125, 22428],
    [9125, 22428, 9125, 20630, 9125, 20630],
    [8783, 20773, 8417, 20849, 8047, 20854],
    [6564, 20854, 5688, 20046, 5060, 18541],
    [4813, 17934, 4543, 17575, 4026, 17508],
    [3756, 17485, 3667, 17373, 3667, 17238],
    [3667, 16968, 4117, 16767, 4565, 16767],
    [5217, 16767, 5778, 17171, 6362, 18002],
    [6812, 18653, 7283, 18945, 7845, 18945],
    [8406, 18945, 8765, 18743, 9282, 18226],
    [9664, 17845, 9956, 17508, 10226, 17283],
];
pub fn github(side: usize) -> ColorImage {
    let scale = side as f32 / 24000.;
    let pos = |x: i16, y: i16| point(x as f32 * scale, y as f32 * scale);
    let mut r = Rasterizer::new(side, side);
    let first = pos(10226, 17284);
    let mut from = first;
    for &[a, b, c, d, x, y] in MARK {
        let end = pos(x, y);
        r.draw_cubic(from, pos(a, b), pos(c, d), end);
        from = end;
    }
    r.draw_line(from, first);
    let mut pixels = vec![Color32::TRANSPARENT; side * side];
    r.for_each_pixel(|i, alpha| {
        pixels[i] = Color32::from_white_alpha((alpha * 255.).round() as u8)
    });
    ColorImage {
        size: [side, side],
        pixels,
    }
}

// Both original ICO files store 32-bit, bottom-up BGRA bitmaps.
pub fn app(light: bool) -> IconData {
    let bytes: &[u8] = if light {
        include_bytes!("tray-light.ico")
    } else {
        include_bytes!("tray-dark.ico")
    };
    let entry = bytes[6..]
        .chunks_exact(16)
        .take(bytes[4] as usize)
        .max_by_key(|e| e[0])
        .unwrap();
    let width = entry[0] as usize;
    let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize + 40;
    let mut rgba = Vec::with_capacity(width * width * 4);
    for row in bytes[offset..offset + width * width * 4]
        .chunks_exact(width * 4)
        .rev()
    {
        for p in row.chunks_exact(4) {
            rgba.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    IconData {
        rgba,
        width: width as u32,
        height: width as u32,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn antialiased_icons_at_windows_scales() {
        for percent in [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500] {
            let n = 20 * percent / 100;
            let mark = github(n);
            assert_eq!(mark.pixels.len(), n * n);
            assert!(
                mark.pixels
                    .iter()
                    .filter(|p| (1..255).contains(&p.a()))
                    .count()
                    > n
            );
            assert_eq!(mark.pixels[(n / 2) * n + n / 2].a(), 0);
        }
    }
    #[test]
    fn original_icons() {
        for light in [true, false] {
            let icon = app(light);
            assert_eq!(icon.rgba.len(), 48 * 48 * 4);
            assert!(icon.rgba.chunks_exact(4).any(|p| p[3] == 255));
        }
        assert_ne!(app(true).rgba, app(false).rgba);
    }
}
