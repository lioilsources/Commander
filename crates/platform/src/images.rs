//! Image decoding for the viewer and the gallery (plan 8.3, 8.4): turned upright by the EXIF
//! orientation, scaled down, thumbnails cached on disk by path, size and change time.

use image::{DynamicImage, ImageDecoder, ImageReader};
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

/// RGBA pixels ready for a texture.
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Decodes `path` upright and no larger than `max_side` on its longer side.
pub fn decode(path: &Path, max_side: u32) -> io::Result<Rgba> {
    let img = decode_upright(path)?;
    let img = if img.width().max(img.height()) > max_side {
        if max_side <= 512 {
            img.thumbnail(max_side, max_side)
        } else {
            img.resize(max_side, max_side, image::imageops::FilterType::Triangle)
        }
    } else {
        img
    };
    let rgba = img.into_rgba8();
    Ok(Rgba { width: rgba.width(), height: rgba.height(), pixels: rgba.into_raw() })
}

/// The `image` decoder with the orientation the camera wrote applied once (plan 8.3).
pub fn decode_upright(path: &Path) -> io::Result<DynamicImage> {
    let bad = |e: image::ImageError| io::Error::new(io::ErrorKind::InvalidData, e.to_string());
    let mut dec = ImageReader::open(path)?.with_guessed_format()?.into_decoder().map_err(bad)?;
    let orient = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(dec).map_err(bad)?;
    img.apply_orientation(orient);
    Ok(img)
}

/// Thumbnails live in `dir`, keyed by path, size, change time and side (plan 8.4).
pub fn thumb_path(dir: &Path, path: &Path, max_side: u32) -> Option<PathBuf> {
    let m = std::fs::metadata(path).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    m.len().hash(&mut h);
    crate::disk::mtime(&m).hash(&mut h);
    max_side.hash(&mut h);
    Some(dir.join(format!("{:016x}.png", h.finish())))
}

/// A thumbnail from the disk cache, or decoded and stored there.
pub fn thumbnail(cache: &Path, path: &Path, max_side: u32) -> io::Result<Rgba> {
    let key = thumb_path(cache, path, max_side);
    if let Some(k) = &key
        && let Ok(img) = image::open(k)
    {
        let rgba = img.into_rgba8();
        return Ok(Rgba { width: rgba.width(), height: rgba.height(), pixels: rgba.into_raw() });
    }
    let t = decode(path, max_side)?;
    if let Some(k) = key {
        let _ = std::fs::create_dir_all(cache);
        let _ = image::save_buffer(&k, &t.pixels, t.width, t.height, image::ColorType::Rgba8);
    }
    Ok(t)
}

/// A video's first frame as a cached thumbnail (plan 8.4), when libmpv is there.
pub fn video_thumbnail(cache: &Path, path: &Path, max_side: u32) -> io::Result<Rgba> {
    let key = thumb_path(cache, path, max_side);
    if let Some(k) = &key
        && let Ok(img) = image::open(k)
    {
        let rgba = img.into_rgba8();
        return Ok(Rgba { width: rgba.width(), height: rgba.height(), pixels: rgba.into_raw() });
    }
    let f = crate::media::first_frame(path).map_err(io::Error::other)?;
    let img = image::RgbaImage::from_raw(f.width as u32, f.height as u32, f.rgba).ok_or_else(|| io::Error::other("frame size"))?;
    let t = DynamicImage::ImageRgba8(img).thumbnail(max_side, max_side).into_rgba8();
    let out = Rgba { width: t.width(), height: t.height(), pixels: t.into_raw() };
    if let Some(k) = key {
        let _ = std::fs::create_dir_all(cache);
        let _ = image::save_buffer(&k, &out.pixels, out.width, out.height, image::ColorType::Rgba8);
    }
    Ok(out)
}

/// Hands a file to the system's default application (plan 8.1). Its window is not ours.
pub fn open_in_system(path: &Path) -> io::Result<()> {
    open::that_detached(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4 × 2 JPEG that says "rotate 90° clockwise" (EXIF orientation 6).
    fn rotated_jpeg(path: &Path) {
        let img = image::RgbImage::from_fn(4, 2, |x, _| image::Rgb([x as u8 * 60, 0, 0]));
        let mut jpg = vec![];
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut jpg), image::ImageFormat::Jpeg).unwrap();
        let tiff: Vec<u8> = [
            b"MM\0\x2A\0\0\0\x08".as_slice(),
            &[0, 1],                                     // one entry
            &[0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0], // Orientation, SHORT, 1, value 6
            &[0, 0, 0, 0],                               // no next IFD
        ]
        .concat();
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend(tiff);
        let len = (app1.len() + 2) as u16;
        let mut out = jpg[..2].to_vec();
        out.extend([0xFF, 0xE1]);
        out.extend(len.to_be_bytes());
        out.extend(app1);
        out.extend(&jpg[2..]);
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn exif_orientation_turns_the_image_upright() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("na-vysku.jpg");
        rotated_jpeg(&p);
        let img = decode(&p, 3000).unwrap();
        assert_eq!((img.width, img.height), (2, 4));
        // Thumbnails are turned the same way and come from the cache the second time.
        let cache = tmp.path().join("thumbs");
        let t = thumbnail(&cache, &p, 320).unwrap();
        assert_eq!((t.width, t.height), (2, 4));
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1);
        let t2 = thumbnail(&cache, &p, 320).unwrap();
        assert_eq!(t2.pixels, t.pixels);
    }

    #[test]
    fn video_thumbnail_is_the_first_frame() {
        if !crate::media::available() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let src = Path::new("av://lavfi:testsrc2=size=1280x720:rate=30");
        let t = video_thumbnail(&tmp.path().join("thumbs"), src, 320).unwrap();
        assert_eq!((t.width, t.height), (320, 180));
    }

    #[test]
    fn broken_files_fail_cleanly() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("rozbity.jpg");
        std::fs::write(&p, b"\xFF\xD8 not really").unwrap();
        assert!(decode(&p, 3000).is_err());
    }
}

/// Plan F5: a gallery page loads quickly once thumbnails are cached.
/// `cargo test -p commander-platform --release --lib images::bench -- --ignored --nocapture`
#[cfg(test)]
mod bench {
    #[test]
    #[ignore]
    fn page_of_12_mpx_photos() {
        let tmp = tempfile::tempdir().unwrap();
        let img = image::RgbImage::from_fn(4000, 3000, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8]));
        let mut paths = vec![];
        for i in 0..10 {
            let p = tmp.path().join(format!("IMG_{i}.jpg"));
            img.save(&p).unwrap();
            paths.push(p);
        }
        let cache = tmp.path().join("thumbs");
        let t = std::time::Instant::now();
        let one = super::decode(&paths[0], 3000).unwrap();
        eprintln!("viewer decode of one 12 Mpx photo: {:?} ({}x{})", t.elapsed(), one.width, one.height);
        // Three workers as in the app.
        let page = |paths: &[std::path::PathBuf]| {
            let t = std::time::Instant::now();
            std::thread::scope(|sc| {
                for chunk in paths.chunks(4) {
                    let cache = cache.clone();
                    sc.spawn(move || {
                        for p in chunk {
                            super::thumbnail(&cache, p, 320).unwrap();
                        }
                    });
                }
            });
            t.elapsed()
        };
        eprintln!("page of 10 thumbnails, cold: {:?}", page(&paths));
        eprintln!("page of 10 thumbnails, cached: {:?}", page(&paths));
    }
}
