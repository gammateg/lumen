use std::{fs::File, io::BufReader};
fn read(path: &str) -> Vec<u8> {
    let mut d = png::Decoder::new(BufReader::new(File::open(path).unwrap()))
        .read_info()
        .unwrap();
    let mut data = vec![0; d.output_buffer_size().unwrap()];
    let info = d.next_frame(&mut data).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgb);
    println!("{}x{}", info.width, info.height);
    data
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let a = read(&args[1]);
    let b = read(&args[2]);
    assert_eq!(a.len(), b.len());
    let diff: Vec<_> = a.iter().zip(b).map(|(x, y)| x.abs_diff(y) as f64).collect();
    let avg = diff.iter().sum::<f64>() / diff.len() as f64;
    let mse = diff.iter().map(|x| x * x).sum::<f64>() / diff.len() as f64;
    println!(
        "MAE {avg:.6}, PSNR {:.3} dB, channels > 2: {}",
        10. * (65025. / mse).log10(),
        diff.iter().filter(|x| **x > 2.).count()
    );
}
