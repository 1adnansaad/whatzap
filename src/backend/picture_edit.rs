//! Crops and turns a picture on its way out, so an attachment can be trimmed
//! before it is sent.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::model::{Doodle, PictureCrop, PictureSource};

/// Quality of an opaque picture written back. The send path passes a JPEG
/// through untouched, so this is the only lossy step for one.
const QUALITY: u8 = 92;

/// A cropped picture, encoded, with the extension its format goes by.
#[derive(Debug)]
pub struct Edited {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
}

/// Largest side of a staged picture's review texture.
pub(crate) const PREVIEW_SIDE: usize = 1024;

/// Resize pasted pixels on a blocking worker, premultiplying transparent colours first.
pub(crate) fn preview(width: usize, height: usize, rgba: &[u8]) -> Option<egui::ColorImage> {
    let (width, height) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    if width == 0 || height == 0 {
        return None;
    }
    // Validate before allocating; opaque pastes can keep borrowing their source.
    image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(width, height, rgba)?;
    let mut pixels = Cow::Borrowed(rgba);
    if rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 255) {
        for pixel in pixels.to_mut().as_chunks_mut::<4>().0 {
            *pixel = egui::Color32::from_rgba_unmultiplied(pixel[0], pixel[1], pixel[2], pixel[3])
                .to_array();
        }
    }
    let picture = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(width, height, &*pixels)?;
    let scale = (PREVIEW_SIDE as f32 / width.max(height) as f32).min(1.0);
    let (w, h) = (
        ((width as f32 * scale) as u32).max(1),
        ((height as f32 * scale) as u32).max(1),
    );
    let small = image::imageops::resize(&picture, w, h, image::imageops::FilterType::Triangle);
    Some(egui::ColorImage::from_rgba_premultiplied(
        [w as usize, h as usize],
        small.as_raw(),
    ))
}

/// A picture's size, read without keeping its pixels.
pub fn inspect(bytes: &[u8]) -> Result<(u32, u32), String> {
    let picture = image::load_from_memory(bytes)
        .map_err(|error| format!("This picture could not be read: {error}"))?;
    Ok((picture.width(), picture.height()))
}

/// The picture with its doodles drawn, turned by whole quarter turns
/// clockwise, then cropped. The crop is measured in the turned picture, which
/// is what the editor showed.
pub fn edit(
    bytes: &[u8],
    crop: PictureCrop,
    turns: u8,
    doodles: &[Doodle],
) -> Result<Edited, String> {
    let picture = image::load_from_memory(bytes)
        .map_err(|error| format!("This picture could not be read: {error}"))?
        .to_rgba8();
    turned_and_cropped(picture, crop, turns, doodles)
}

/// The same for a pasted picture, which has no file to read back.
pub fn edit_pasted(
    rgba: &[u8],
    width: u32,
    height: u32,
    crop: PictureCrop,
    turns: u8,
    doodles: &[Doodle],
) -> Result<Edited, String> {
    let picture = image::RgbaImage::from_raw(width.max(1), height.max(1), rgba.to_vec())
        .ok_or_else(|| "This picture could not be read".to_owned())?;
    turned_and_cropped(picture, crop, turns, doodles)
}

/// Turns and crops a staged picture, writes the result in `dir` beside the
/// other media, and answers with the file it wrote. The name comes from the
/// picture's own bytes, so the same crop of the same picture is written once.
pub fn write(
    source: &PictureSource,
    width: u32,
    height: u32,
    crop: PictureCrop,
    turns: u8,
    doodles: &[Doodle],
    dir: &Path,
) -> Result<PathBuf, String> {
    let picture = match source {
        PictureSource::File(path) => std::fs::read(path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| edit(&bytes, crop, turns, doodles)),
        PictureSource::Pasted(rgba) => edit_pasted(rgba, width, height, crop, turns, doodles),
    }?;
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let name = super::sticker_store::content_hash(&picture.bytes);
    let path = dir.join(format!("{name}.{}", picture.extension));
    std::fs::write(&path, picture.bytes).map_err(|error| error.to_string())?;
    Ok(path)
}

/// Draws on the picture, turns it, keeps the region, and writes it out.
fn turned_and_cropped(
    mut picture: image::RgbaImage,
    crop: PictureCrop,
    turns: u8,
    doodles: &[Doodle],
) -> Result<Edited, String> {
    paint_doodles(&mut picture, doodles);
    let picture = match turns % 4 {
        1 => image::imageops::rotate90(&picture),
        2 => image::imageops::rotate180(&picture),
        3 => image::imageops::rotate270(&picture),
        _ => picture,
    };
    let (width, height) = picture.dimensions();
    let crop = crop.clamped(width, height);
    let kept =
        image::imageops::crop_imm(&picture, crop.x, crop.y, crop.width, crop.height).to_image();
    encode(&kept)
}

/// Fork (FORK.md): paints the lines drawn in the editor onto the picture, in
/// its own pixels, each with soft edges and as one coat, so where a line
/// crosses itself is no darker.
fn paint_doodles(picture: &mut image::RgbaImage, doodles: &[Doodle]) {
    let (width, height) = picture.dimensions();
    for doodle in doodles {
        let Some(&first) = doodle.points.first() else {
            continue;
        };
        let radius = (doodle.width / 2.0).max(0.5);
        let reach = radius + 1.0;
        let (mut low, mut high) = (first, first);
        for point in &doodle.points {
            low = [low[0].min(point[0]), low[1].min(point[1])];
            high = [high[0].max(point[0]), high[1].max(point[1])];
        }
        // The pixels the line can touch, inside the picture.
        let span = |low: f32, high: f32, size: u32| {
            let start = (low - reach).floor().clamp(0.0, size as f32) as u32;
            let end = (high + reach).ceil().clamp(0.0, size as f32) as u32;
            start..end
        };
        let (xs, ys) = (span(low[0], high[0], width), span(low[1], high[1], height));
        if xs.is_empty() || ys.is_empty() {
            continue;
        }
        let stride = (xs.end - xs.start) as usize;
        let mut cover = vec![0u8; stride * (ys.end - ys.start) as usize];
        // A single tap is a dot: a segment from the point to itself.
        let pairs: Vec<[[f32; 2]; 2]> = if doodle.points.len() == 1 {
            vec![[first, first]]
        } else {
            doodle
                .points
                .windows(2)
                .map(|pair| [pair[0], pair[1]])
                .collect()
        };
        for [from, to] in pairs {
            let near_x = span(from[0].min(to[0]), from[0].max(to[0]), width);
            let near_y = span(from[1].min(to[1]), from[1].max(to[1]), height);
            for y in near_y {
                for x in near_x.clone() {
                    let away = distance([x as f32 + 0.5, y as f32 + 0.5], from, to);
                    let covered = ((radius + 0.5 - away).clamp(0.0, 1.0) * 255.0) as u8;
                    let at = (y - ys.start) as usize * stride + (x - xs.start) as usize;
                    cover[at] = cover[at].max(covered);
                }
            }
        }
        let [red, green, blue, alpha] = doodle.color;
        for y in ys.clone() {
            for x in xs.clone() {
                let at = (y - ys.start) as usize * stride + (x - xs.start) as usize;
                let amount = f32::from(cover[at]) / 255.0 * f32::from(alpha) / 255.0;
                if amount == 0.0 {
                    continue;
                }
                let pixel = picture.get_pixel_mut(x, y);
                for (channel, value) in pixel.0.iter_mut().zip([red, green, blue, u8::MAX]) {
                    *channel = (f32::from(value) * amount + f32::from(*channel) * (1.0 - amount))
                        .round() as u8;
                }
            }
        }
    }
}

/// How far `point` is from the segment between `from` and `to`.
fn distance(point: [f32; 2], from: [f32; 2], to: [f32; 2]) -> f32 {
    let along = [to[0] - from[0], to[1] - from[1]];
    let length = along[0] * along[0] + along[1] * along[1];
    let t = if length == 0.0 {
        0.0
    } else {
        (((point[0] - from[0]) * along[0] + (point[1] - from[1]) * along[1]) / length)
            .clamp(0.0, 1.0)
    };
    let nearest = [from[0] + t * along[0], from[1] + t * along[1]];
    ((point[0] - nearest[0]).powi(2) + (point[1] - nearest[1]).powi(2)).sqrt()
}

/// Writes the picture as a PNG when any of it is see-through, so the crop
/// keeps its transparency, and as a JPEG otherwise.
fn encode(picture: &image::RgbaImage) -> Result<Edited, String> {
    use image::ImageEncoder;
    let (width, height) = picture.dimensions();
    let mut bytes = Vec::new();
    if picture.pixels().any(|pixel| pixel[3] < u8::MAX) {
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                picture.as_raw(),
                width,
                height,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|error| format!("Could not write the picture: {error}"))?;
        return Ok(Edited {
            bytes,
            extension: "png",
        });
    }
    let opaque = image::DynamicImage::ImageRgba8(picture.clone()).to_rgb8();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, QUALITY)
        .write_image(
            opaque.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| format!("Could not write the picture: {error}"))?;
    Ok(Edited {
        bytes,
        extension: "jpg",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fork (FORK.md): a doodle lands on the source's pixels before the turn,
    /// so it stays on what it was drawn over, with soft edges.
    #[test]
    fn doodles_are_painted_before_the_turn() {
        let red = Doodle {
            color: [255, 0, 0, 255],
            width: 2.0,
            points: vec![[0.0, 1.0], [4.0, 1.0]],
        };
        let mut picture = image::RgbaImage::from_pixel(4, 2, image::Rgba([0, 0, 255, 255]));
        paint_doodles(&mut picture, std::slice::from_ref(&red));
        assert_eq!(picture.get_pixel(2, 0).0, [255, 0, 0, 255], "on the line");
        assert_eq!(picture.get_pixel(2, 1).0, [255, 0, 0, 255], "on the line");
        let dot = Doodle {
            points: vec![[1.0, 1.0]],
            width: 1.0,
            ..red.clone()
        };
        let mut picture = image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 255, 255]));
        paint_doodles(&mut picture, &[dot]);
        assert_eq!(
            picture.get_pixel(3, 3).0,
            [0, 0, 255, 255],
            "away from the dot"
        );
        let soft = picture.get_pixel(1, 1).0;
        assert!(soft[0] > 0 && soft[2] > 0, "a soft edge: {soft:?}");
        // Turned a quarter clockwise, the top row of a 4x2 picture becomes the
        // right column of a 2x4 one.
        let top = Doodle {
            points: vec![[0.0, 0.5], [4.0, 0.5]],
            width: 1.0,
            ..red
        };
        // One see-through pixel, under no line, keeps it a lossless PNG.
        let png = {
            let mut source = image::RgbaImage::from_pixel(4, 2, image::Rgba([0, 0, 255, 255]));
            source.put_pixel(0, 1, image::Rgba([0, 0, 0, 0]));
            let mut bytes = Vec::new();
            source
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    image::ImageFormat::Png,
                )
                .unwrap();
            bytes
        };
        let edited = edit(&png, PictureCrop::full(2, 4), 1, &[top]).expect("edits");
        assert_eq!(edited.extension, "png");
        let turned = image::load_from_memory(&edited.bytes).unwrap().to_rgba8();
        assert_eq!(turned.dimensions(), (2, 4));
        assert_eq!(
            turned.get_pixel(1, 2).0,
            [255, 0, 0, 255],
            "the right column"
        );
        assert_eq!(turned.get_pixel(0, 2).0, [0, 0, 255, 255], "the left one");
    }

    /// Both orientations are bounded, alpha is retained, and malformed buffers are refused.
    #[test]
    fn pasted_preview_is_bounded_and_rejects_bad_pixels() {
        for (width, height, expected) in [
            (2048, 1024, [1024, 512]),
            (1024, 2048, [512, 1024]),
            (8, 4, [8, 4]),
        ] {
            let pixels = [80, 120, 180, 100].repeat(width * height);
            let result = preview(width, height, &pixels).unwrap();
            assert_eq!(result.resolution(), expected);
            assert_eq!(
                result.pixels()[0],
                egui::Color32::from_rgba_unmultiplied(80, 120, 180, 100)
            );
            assert_eq!(&pixels[..4], &[80, 120, 180, 100]);
        }
        assert!(preview(0, 1, &[]).is_none());
        assert!(preview(2, 2, &[255; 4]).is_none());
        assert!(preview(usize::MAX, 2, &[255; 4]).is_none());
    }

    /// Hidden RGB values cannot bleed through a transparent edge during downsampling.
    #[test]
    fn pasted_preview_transparent_edges_ignore_hidden_colour() {
        let pixels = |hidden: [u8; 4]| {
            [vec![255, 0, 0, 255], hidden.to_vec()]
                .concat()
                .repeat(1024)
        };
        let blue = preview(2048, 1, &pixels([0, 0, 255, 0])).unwrap();
        let black = preview(2048, 1, &pixels([0, 0, 0, 0])).unwrap();
        assert_eq!(blue.pixels(), black.pixels());
        for pixel in blue.pixels() {
            let [red, green, blue, alpha] = pixel.to_array();
            assert_eq!(red, alpha);
            assert_eq!((green, blue), (0, 0));
            assert!((100..=155).contains(&alpha));
        }
    }

    /// A picture whose top-left pixel is red, so a turn can be told apart
    /// from the other direction.
    fn png(width: u32, height: u32) -> Vec<u8> {
        use image::ImageEncoder;
        let picture = image::RgbaImage::from_fn(width, height, |x, y| {
            if x == 0 && y == 0 {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 255, 255])
            }
        });
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(&picture, width, height, image::ExtendedColorType::Rgba8)
            .expect("encodes");
        bytes
    }

    fn decoded(edited: &Edited) -> image::RgbaImage {
        image::load_from_memory(&edited.bytes)
            .expect("decodes")
            .to_rgba8()
    }

    #[test]
    fn a_picture_reports_its_size() {
        assert_eq!(inspect(&png(800, 600)).expect("reads"), (800, 600));
        assert!(inspect(b"not a picture").is_err());
    }

    #[test]
    fn a_crop_keeps_only_the_region_it_names() {
        let bytes = edit(
            &png(800, 600),
            PictureCrop {
                x: 100,
                y: 50,
                width: 200,
                height: 120,
            },
            0,
            &[],
        )
        .expect("edits");
        assert_eq!(decoded(&bytes).dimensions(), (200, 120));
    }

    #[test]
    fn a_quarter_turn_clockwise_moves_the_top_left_to_the_top_right() {
        let bytes = edit(&png(4, 2), PictureCrop::full(2, 4), 1, &[]).expect("edits");
        let picture = decoded(&bytes);
        assert_eq!(picture.dimensions(), (2, 4));
        // The red corner started top-left of a wide picture, so turning
        // clockwise carries it to the top-right of a tall one. The write is
        // lossy, so the channels are compared rather than their exact values.
        let top_right = picture.get_pixel(1, 0);
        assert!(
            top_right[0] > 200 && top_right[2] < 60,
            "red at the top right, got {top_right:?}"
        );
        let top_left = picture.get_pixel(0, 0);
        assert!(
            top_left[2] > 200 && top_left[0] < 60,
            "blue at the top left, got {top_left:?}"
        );
    }

    #[test]
    fn turning_and_cropping_measure_the_crop_after_the_turn() {
        // The same region the editor showed, in the turned picture.
        let bytes = edit(
            &png(4, 2),
            PictureCrop {
                x: 1,
                y: 0,
                width: 1,
                height: 2,
            },
            1,
            &[],
        )
        .expect("edits");
        let picture = decoded(&bytes);
        assert_eq!(picture.dimensions(), (1, 2));
        let corner = picture.get_pixel(0, 0);
        assert!(
            corner[0] > 200 && corner[2] < 60,
            "the red corner, got {corner:?}"
        );
    }

    #[test]
    fn see_through_pixels_stay_see_through() {
        use image::ImageEncoder;
        let mut source = Vec::new();
        image::codecs::png::PngEncoder::new(&mut source)
            .write_image(
                image::RgbaImage::from_fn(8, 8, |x, _| {
                    image::Rgba([10, 20, 30, if x < 4 { 0 } else { 128 }])
                })
                .as_raw(),
                8,
                8,
                image::ExtendedColorType::Rgba8,
            )
            .expect("encodes");
        let edited = edit(&source, PictureCrop::full(8, 8), 0, &[]).expect("edits");
        assert_eq!(edited.extension, "png");
        let picture = decoded(&edited);
        assert_eq!(picture.get_pixel(2, 2)[3], 0);
        assert_eq!(*picture.get_pixel(6, 2), image::Rgba([10, 20, 30, 128]));
    }

    #[test]
    fn an_opaque_picture_is_written_as_a_jpeg() {
        let edited = edit(&png(8, 8), PictureCrop::full(8, 8), 0, &[]).expect("edits");
        assert_eq!(edited.extension, "jpg");
    }

    #[test]
    fn a_pasted_picture_is_turned_and_cropped_like_a_file() {
        // The same red corner as the encoded fixture, as straight RGBA.
        let (width, height) = (4u32, 2u32);
        let mut rgba = [0u8, 0, 255, 255].repeat((width * height) as usize);
        rgba[..4].copy_from_slice(&[255, 0, 0, 255]);
        let bytes =
            edit_pasted(&rgba, width, height, PictureCrop::full(2, 4), 1, &[]).expect("edits");
        let picture = decoded(&bytes);
        assert_eq!(picture.dimensions(), (2, 4));
        let top_right = picture.get_pixel(1, 0);
        assert!(
            top_right[0] > 200 && top_right[2] < 60,
            "red at the top right, got {top_right:?}"
        );
    }

    #[test]
    fn a_pasted_picture_that_is_not_rgba_is_refused() {
        assert!(edit_pasted(&[0, 0, 0], 4, 4, PictureCrop::full(4, 4), 0, &[]).is_err());
    }

    #[test]
    fn writing_a_crop_puts_it_under_its_own_bytes() {
        let root = tempfile::tempdir().expect("makes the directory");
        let dir = root.path().to_path_buf();
        let source = dir.join("source.png");
        std::fs::write(&source, png(800, 600)).expect("writes the source");
        let crop = PictureCrop {
            x: 100,
            y: 50,
            width: 200,
            height: 120,
        };
        let written = write(
            &PictureSource::File(source.clone()),
            800,
            600,
            crop,
            0,
            &[],
            &dir,
        )
        .expect("writes the crop");
        assert_eq!(
            written.extension().and_then(|kind| kind.to_str()),
            Some("jpg")
        );
        assert_eq!(read(&written).dimensions(), (200, 120));
        // The same crop of the same picture lands on the same name, so a
        // second look at it writes nothing new.
        let again = write(&PictureSource::File(source), 800, 600, crop, 0, &[], &dir)
            .expect("writes it again");
        assert_eq!(again, written);
        // A pasted picture goes the same way, from the pixels it was given.
        let pasted = std::sync::Arc::new([0u8, 0, 255, 255].repeat(800 * 600));
        let pasted = write(&PictureSource::Pasted(pasted), 800, 600, crop, 0, &[], &dir)
            .expect("writes the pasted crop");
        assert_eq!(read(&pasted).dimensions(), (200, 120));
    }

    fn read(path: &Path) -> image::RgbaImage {
        image::open(path).expect("decodes").to_rgba8()
    }

    #[test]
    fn writing_a_crop_of_a_missing_picture_says_so() {
        let root = tempfile::tempdir().expect("makes the directory");
        let dir = root.path().to_path_buf();
        let error = write(
            &PictureSource::File(dir.join("gone.png")),
            4,
            4,
            PictureCrop::full(4, 4),
            0,
            &[],
            &dir,
        )
        .expect_err("refuses");
        assert!(!error.is_empty());
    }
}
