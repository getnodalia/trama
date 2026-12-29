//! Placement policy for screenshots. Print density alone must not shrink a scan.

const POINTS_PER_INCH: f64 = 72.0;
const DENSITY_TOLERANCE: f64 = 0.005;

pub fn pixel_density(bytes: &[u8]) -> f64 {
    let Some((x, y)) = nodalia_raster::png::dpi(bytes) else { return 1.0 };
    let scale = x / POINTS_PER_INCH;
    let whole = scale.round();
    if x == y && (2.0..=4.0).contains(&whole) && (scale - whole).abs() < DENSITY_TOLERANCE { whole } else { 1.0 }
}

pub fn placed_size(pixel_width: u32, pixel_height: u32, density: f64, max_side: f64) -> (f64, f64) {
    let (w, h) = (f64::from(pixel_width) / density, f64::from(pixel_height) / density);
    let fit = (max_side / w.max(h)).min(1.0);
    (w * fit, h * fit)
}
