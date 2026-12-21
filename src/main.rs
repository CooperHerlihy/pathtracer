use std::error::Error;
use std::fs::File;
use std::io::BufWriter;

fn main() -> Result<(), Box<dyn Error>> {
    let width = 256;
    let height = 256;

    let output = generate(width, height);

    save_rgba(output.as_slice(), 256, 256, "output/out.png")?;
    Ok(())
}

fn generate(width: usize, height: usize) -> Vec<u8> {
    let mut buf: Vec<u8> = vec![0; width * height * 4];

    for y in 0..width {
        let percent = 100.0 * y as f64 / height as f64;
        println!("Tracing row {y}/{height} ({percent}%)");

        for x in 0..height {
            buf[y * width * 4 + x * 4 + 0] = x as u8;
            buf[y * width * 4 + x * 4 + 1] = y as u8;
            buf[y * width * 4 + x * 4 + 2] = 255;
            buf[y * width * 4 + x * 4 + 3] = 255;
        }
    }

    buf
}

fn save_rgba(pixels: &[u8], width: u32, height: u32, path: &str) -> Result<(), Box<dyn Error>> {
    assert_eq!(pixels.len(), (width * height * 4) as usize);

    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(pixels)?;

    Ok(())
}
