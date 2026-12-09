use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use zstd::stream::write::Encoder;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input_path = r"C:\Users\pqcai\AppData\Local\Temp\runit-void-20240301-1.tar";
    let output_path = r"H:\rustos\xbps-src\build\repo\runit-void-20240301-1.xbps";

    let input_file = File::open(input_path)?;
    let mut reader = BufReader::new(input_file);

    let output_file = File::create(output_path)?;
    let mut writer = BufWriter::new(output_file);

    let mut encoder = Encoder::new(&mut writer, 3)?;
    std::io::copy(&mut reader, &mut encoder)?;
    encoder.finish()?;

    println!("Compressed package created at: {}", output_path);
    Ok(())
}