use image::{GenericImageView, ImageFormat, Rgba};
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedactionKind {
    SolidBlack,
    Pixelate,
    Blur,
}

impl RedactionKind {
    pub fn from_str(s: &str) -> Self {
        match s {
            "solid" => RedactionKind::SolidBlack,
            "pixelate" => RedactionKind::Pixelate,
            _ => RedactionKind::Blur,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedactionRectPct {
    pub x_pct: u32,
    pub y_pct: u32,
    pub w_pct: u32,
    pub h_pct: u32,
    pub kind: RedactionKind,
}

pub fn apply_redactions_to_file(
    original_path: &Path,
    regions: &[RedactionRectPct],
) -> Result<Vec<u8>, String> {
    let img = image::open(original_path).map_err(|e| e.to_string())?;
    let (w, h) = img.dimensions();
    let mut rgba = img.to_rgba8();

    for rect in regions {
        let rx = ((rect.x_pct.min(99) as u64 * w as u64) / 100) as u32;
        let ry = ((rect.y_pct.min(99) as u64 * h as u64) / 100) as u32;
        let rw = (((rect.w_pct.clamp(1, 100) as u64 * w as u64) / 100) as u32).max(1);
        let rh = (((rect.h_pct.clamp(1, 100) as u64 * h as u64) / 100) as u32).max(1);
        let x2 = (rx + rw).min(w);
        let y2 = (ry + rh).min(h);

        match rect.kind {
            RedactionKind::SolidBlack => {
                for py in ry..y2 {
                    for px in rx..x2 {
                        rgba.put_pixel(px, py, Rgba([16, 18, 22, 255]));
                    }
                }
            }
            RedactionKind::Pixelate | RedactionKind::Blur => {
                let block = if rect.kind == RedactionKind::Pixelate {
                    14
                } else {
                    8
                };
                let mut by = ry;
                while by < y2 {
                    let mut bx = rx;
                    while bx < x2 {
                        let bw = (bx + block).min(x2);
                        let bh = (by + block).min(y2);
                        let (mut sr, mut sg, mut sb, mut sa, mut cnt) =
                            (0u64, 0u64, 0u64, 0u64, 0u64);
                        for py in by..bh {
                            for px in bx..bw {
                                let p = rgba.get_pixel(px, py).0;
                                sr += p[0] as u64;
                                sg += p[1] as u64;
                                sb += p[2] as u64;
                                sa += p[3] as u64;
                                cnt += 1;
                            }
                        }
                        let div = cnt.max(1);
                        let avg = Rgba([
                            (sr / div) as u8,
                            (sg / div) as u8,
                            (sb / div) as u8,
                            (sa / div) as u8,
                        ]);
                        for py in by..bh {
                            for px in bx..bw {
                                rgba.put_pixel(px, py, avg);
                            }
                        }
                        bx += block;
                    }
                    by += block;
                }
            }
        }
    }

    let dyn_out = image::DynamicImage::ImageRgba8(rgba);
    let mut out = Cursor::new(Vec::new());
    dyn_out
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;

    #[test]
    fn test_screenshot_redaction_preserves_outside_pixels() {
        let tmp = std::env::temp_dir().join("clipcraft_redact_test.png");
        let mut src = RgbaImage::new(40, 40);
        for p in src.pixels_mut() {
            *p = Rgba([255, 255, 255, 255]);
        }
        src.save(&tmp).unwrap();

        let png = apply_redactions_to_file(
            &tmp,
            &[RedactionRectPct {
                x_pct: 50,
                y_pct: 50,
                w_pct: 50,
                h_pct: 50,
                kind: RedactionKind::SolidBlack,
            }],
        )
        .unwrap();

        let out = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(out.get_pixel(5, 5).0, [255, 255, 255, 255]);
        assert_eq!(out.get_pixel(30, 30).0, [16, 18, 22, 255]);
        let _ = std::fs::remove_file(tmp);
    }
}
