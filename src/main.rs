use anyhow::anyhow;
use byteorder::ReadBytesExt;
use clap::Parser;
use png::ColorType;
use std::fs::File;
use std::io::BufReader;
use std::io::BufWriter;
use std::os::unix::fs::MetadataExt;

const COLOURS: [[u8; 3]; 4] = [[255, 255, 255], [255, 0, 0], [0, 0, 255], [0, 255, 0]];
const TILE_SIZE: u32 = 8;

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Args {
    input: String,

    output: String,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    if args.input.ends_with("png") {
        encode(&args.input, &args.output)?;
    } else {
        decode(&args.input, &args.output)?;
    }

    Ok(())
}

fn decode(input: &str, output: &str) -> anyhow::Result<()> {
    let mut file = File::open(&input)?;
    let size = file.metadata()?.size();
    let tiles = (size / 16) as u32;
    let tiles_per_row = 16;
    let bytes_per_row = tiles_per_row * TILE_SIZE;
    let bytes_per_tile_row = bytes_per_row * TILE_SIZE;
    let mut palette = vec![0u8; (tiles * 64) as usize];

    for tile_id in 0..tiles {
        for row_id in 0..TILE_SIZE {
            let lo = file.read_u8()?;
            let hi = file.read_u8()?;

            let tile_row = tile_id / tiles_per_row;
            let pixel_row = tile_row * bytes_per_tile_row + row_id * bytes_per_row;
            let tile_column = tile_id % tiles_per_row;
            let pixel_column = tile_column * TILE_SIZE;

            let mut current_index = pixel_row + pixel_column;
            for j in 0..TILE_SIZE {
                let i = 7 - j;

                let index = ((lo >> i) & 1) + (((hi >> i) & 1) << 1);
                palette[current_index as usize] = index;
                current_index += 1;
            }
        }
    }

    let file = File::create(output).unwrap();
    let ref mut w = BufWriter::new(file);
    let mut png = png::Encoder::new(
        w,
        tiles_per_row * TILE_SIZE,
        (tiles / tiles_per_row) * TILE_SIZE,
    );
    png.set_color(png::ColorType::Indexed);
    png.set_palette(COLOURS.as_flattened());
    let mut writer = png.write_header()?;
    writer.write_image_data(&palette)?;
    writer.finish()?;

    Ok(())
}

fn encode(input: &str, output: &str) -> anyhow::Result<()> {
    let decoder = png::Decoder::new(BufReader::new(File::open(input)?));
    let mut reader = decoder.read_info()?;

    let info = reader.info();
    if info.color_type != ColorType::Indexed {
        return Err(anyhow!("Input image is not indexed."));
    }
    if (info.width % 8) != 0 || (info.height % 8) != 0 {
        return Err(anyhow!("Image's dimensions must be a multiple of 8."));
    }

    let w = info.width;
    let h = info.height;

    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf)?;
    let bytes = &buf[..info.buffer_size()];

    let tiles_per_row = w / TILE_SIZE;
    let tiles_per_col = h / TILE_SIZE;
    let mut bin = vec![];

    for ty in 0..tiles_per_col {
        for tx in 0..tiles_per_row {
            for row in 0..TILE_SIZE {
                let mut lo = 0u8;
                let mut hi = 0u8;
                let starting_byte = (ty * TILE_SIZE + row) * w + tx * TILE_SIZE;

                for pixel in 0..TILE_SIZE {
                    let byte = bytes[(starting_byte + pixel) as usize];

                    lo <<= 1;
                    hi <<= 1;

                    lo |= byte & 1;
                    hi |= (byte >> 1) & 1;
                }

                bin.push(lo);
                bin.push(hi);
            }
        }
    }

    std::fs::write(output, bin)?;

    Ok(())
}
