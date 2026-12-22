//! Generate a seamless ceramic material for the texture example.
use image::{GrayImage, RgbImage};
fn main() {
    let mut albedo = RgbImage::new(512, 512);
    let mut rough = GrayImage::new(512, 512);
    for y in 0u32..512 {
        for x in 0u32..512 {
            let i = x % 128;
            let j = y % 128;
            let u = (i as f32 - 63.5) / 64.;
            let v = (j as f32 - 63.5) / 64.;
            let r = (u * u + v * v).sqrt();
            let theta = v.atan2(u);
            let n =
                (x.wrapping_mul(3668339987u32) ^ y.wrapping_mul(2246822519u32)).wrapping_mul(2573);
            let hash = ((n >> 16) % 256) as f32 / 255.;
            let edge = i.min(127 - i).min(j.min(127 - j));
            let (c, b): ([u8; 3], u8) = if edge < 2 {
                ([180, 161, 123], 230)
            } else if edge == 2 {
                ([50, 55, 51], 113)
            } else if (r - 0.82).abs() < 0.027
                || (r - 0.22).abs() < 0.04
                || (u.abs() + v.abs() - 1.36).abs() < 0.045
            {
                ([225, 149, 58], 87)
            } else if r < 0.48 + 0.26 * (theta * 8.).cos() {
                ([216, 226, 210], 62)
            } else if ((u.abs() - 0.97).powi(2) + (v.abs() - 0.97).powi(2)).sqrt() < 0.36 {
                ([82, 165, 155], 68)
            } else {
                ([23, 83, 98], 79)
            };
            albedo.put_pixel(
                x,
                y,
                image::Rgb(c.map(|a| (a as f32 * (0.90 + 0.15 * hash)) as u8)),
            );
            rough.put_pixel(x, y, image::Luma([(b as f32 + 15. * hash) as u8]));
        }
    }
    albedo.save("examples/ceramic.png").unwrap();
    rough.save("examples/roughness.png").unwrap()
}
