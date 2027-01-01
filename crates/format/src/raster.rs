//! Native channel buffers shared by document previews and canvas rendering.

/// Read supported BMPs without expanding opaque samples to RGBA before a resize.
pub fn bmp_samples(reader: &nodalia_raster::decode::Decoder<'_>, max_bytes: u64) -> Option<image::DynamicImage> {
    image8(reader.dimensions(), reader.layout(), reader.samples8(max_bytes).ok()?)
}

/// Retain native channels and depth until *after* resampling. Expanding everything to
/// RGBA8 first would lose grey-profile handling and round 16-bit samples twice.
pub fn png_samples(reader: &nodalia_raster::png::decode::Decoder<'_>) -> Option<image::DynamicImage> {
    if reader.is_16_bit() {
        image16(reader.dimensions(), reader.layout(), reader.samples16().ok()?)
    } else {
        image8(reader.dimensions(), reader.layout(), reader.samples8().ok()?)
    }
}

/// Reduce PNG rows before converting channels. Reject the entire image if the final row fails validation.
pub fn png_thumbnail(rows: nodalia_raster::png::decode::Rows<&[u8]>, side: u32) -> Option<image::DynamicImage> {
    use nodalia_raster::reduce::{thumbnail8, thumbnail16};
    let (w, h) = rows.dimensions();
    let scale = f64::from(side.clamp(1, w.max(h))) / f64::from(w.max(h));
    let scaled = |v| ((f64::from(v) * scale).round() as u32).max(1);
    let to = (scaled(w), scaled(h));
    if rows.is_16_bit() { image16(to, rows.layout(), thumbnail16(rows, to).ok()?) } else { image8(to, rows.layout(), thumbnail8(rows, to).ok()?) }
}

fn image8((w, h): (u32, u32), layout: nodalia_raster::encode::Layout, data: Vec<u8>) -> Option<image::DynamicImage> {
    use image::{DynamicImage, ImageBuffer};
    use nodalia_raster::encode::Layout;
    Some(match layout {
        Layout::Gray => DynamicImage::ImageLuma8(ImageBuffer::from_raw(w, h, data)?),
        Layout::GrayAlpha => DynamicImage::ImageLumaA8(ImageBuffer::from_raw(w, h, data)?),
        Layout::Rgb => DynamicImage::ImageRgb8(ImageBuffer::from_raw(w, h, data)?),
        Layout::Rgba => DynamicImage::ImageRgba8(ImageBuffer::from_raw(w, h, data)?),
    })
}

fn image16((w, h): (u32, u32), layout: nodalia_raster::encode::Layout, data: Vec<u16>) -> Option<image::DynamicImage> {
    use image::{DynamicImage, ImageBuffer};
    use nodalia_raster::encode::Layout;
    Some(match layout {
        Layout::Gray => DynamicImage::ImageLuma16(ImageBuffer::from_raw(w, h, data)?),
        Layout::GrayAlpha => DynamicImage::ImageLumaA16(ImageBuffer::from_raw(w, h, data)?),
        Layout::Rgb => DynamicImage::ImageRgb16(ImageBuffer::from_raw(w, h, data)?),
        Layout::Rgba => DynamicImage::ImageRgba16(ImageBuffer::from_raw(w, h, data)?),
    })
}
