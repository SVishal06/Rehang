//! Decoding, trimming, thumbnails and colour.
use crate::github::{blob_sha, suits_desktop};
use fast_image_resize::{images::Image, PixelType, ResizeOptions, Resizer};
use image::{codecs::jpeg::JpegEncoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage};
use std::io::Cursor;

pub struct Prepared {
    pub id: String,
    pub ext: &'static str,
    /// The file Windows will use.
    pub image: Vec<u8>,
    pub thumb: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub hue: f64,
    pub chroma: f64,
}

fn decode(bytes: &[u8]) -> Option<(DynamicImage, ImageFormat)> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let format = reader.format()?;
    let mut decoder = reader.into_decoder().ok()?;
    let turn = decoder.orientation().ok()?;
    let mut img = DynamicImage::from_decoder(decoder).ok()?;
    img.apply_orientation(turn);
    Some((img, format))
}

/// Transparent areas become dark grey, as they would look odd in black or white.
fn flatten(img: &DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let rgba = img.to_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let mix = |v: u8| ((u32::from(v) * u32::from(a) + 28 * (255 - u32::from(a))) / 255) as u8;
        image::Rgb([mix(r), mix(g), mix(b)])
    })
}

fn cover(src: &RgbImage, w: u32, h: u32) -> Option<RgbImage> {
    let from = Image::from_vec_u8(src.width(), src.height(), src.as_raw().clone(), PixelType::U8x3).ok()?;
    let mut to = Image::new(w, h, PixelType::U8x3);
    let opts = ResizeOptions::new().fit_into_destination(Some((0.5, 0.5)));
    Resizer::new().resize(&from, &mut to, &opts).ok()?;
    RgbImage::from_raw(w, h, to.into_vec())
}

fn jpeg(img: &RgbImage, quality: u8) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, quality).encode_image(img).ok()?;
    Some(out)
}

pub fn thumbnail(bytes: &[u8]) -> Option<Vec<u8>> {
    jpeg(&cover(&flatten(&decode(bytes)?.0), 1120, 630)?, 88)
}

/// Slow for big pictures, so call it off the main thread. None means it isn't usable as a wallpaper.
pub fn prepare(bytes: Vec<u8>, trim: Option<f64>, strict: bool) -> Option<Prepared> {
    let id = blob_sha(&bytes);
    let (mut img, format) = decode(&bytes)?;
    if strict && !suits_desktop(img.width(), img.height()) {
        return None;
    }
    // Museum scans keep a sliver of frame at the edge.
    let cut = trim.map_or(0, |t| (f64::from(img.width().max(img.height())) * t).ceil() as u32);
    if cut > 0 && img.width() > cut * 4 && img.height() > cut * 4 {
        img = img.crop_imm(cut, cut, img.width() - cut * 2, img.height() - cut * 2);
    }
    let rgb = flatten(&img);
    // Windows can't use WebP directly.
    let (image, ext) = match format {
        ImageFormat::Png if cut == 0 => (bytes, "png"),
        ImageFormat::Jpeg if cut == 0 => (bytes, "jpg"),
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP => (jpeg(&rgb, 95)?, "jpg"),
        _ => return None,
    };
    let thumb = cover(&rgb, 1120, 630)?;
    let (hue, chroma) = average_tint(&cover(&thumb, 48, 27)?);
    Some(Prepared { id, ext, image, thumb: jpeg(&thumb, 88)?, width: rgb.width(), height: rgb.height(), hue, chroma })
}

/// Average colour as OKLCH hue and chroma. Greys come back with chroma near 0.
pub fn average_tint(img: &RgbImage) -> (f64, f64) {
    let lin = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (mut a, mut b) = (0.0, 0.0);
    for p in img.pixels() {
        let [r, g, bl] = p.0.map(lin);
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * bl).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * bl).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * bl).cbrt();
        a += 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
        b += 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
    }
    let n = f64::from((img.width() * img.height()).max(1));
    let (a, b) = (a / n, b / n);
    (b.atan2(a).to_degrees().rem_euclid(360.0).round() % 360.0, (a.hypot(b) * 1000.0).round() / 1000.0)
}
