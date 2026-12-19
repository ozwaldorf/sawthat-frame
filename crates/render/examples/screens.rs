//! Draw firmware screens to PNGs as the panel shows them, by building the firmware's own
//! drawing code for the host.
//!
//! Usage: screens <out-prefix> [demo message, as written in CONFIG.TXT]

use std::{env, fs, io::BufWriter};

use sawthat_render::palette::PALETTE;

#[allow(dead_code)]
#[path = "../../firmware/src/epd/mod.rs"]
mod epd;
#[allow(dead_code)]
#[path = "../../firmware/src/framebuffer.rs"]
mod framebuffer;
#[allow(dead_code)]
#[path = "../../firmware/src/orientation.rs"]
mod orientation;
#[allow(dead_code)]
#[path = "../../firmware/src/progress.rs"]
mod progress;

use epd::{HEIGHT, WIDTH};
use framebuffer::Framebuffer;
use orientation::Orientation;

/// Palette index of a panel color value, undoing `framebuffer::remap_color`
fn palette_index(panel: u8) -> u8 {
    (0..PALETTE.len() as u8)
        .find(|&index| framebuffer::remap_color(index) == panel)
        .expect("panel color outside the palette")
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let (out, message) = match args.as_slice() {
        [_, out] => (out, None),
        [_, out, message] => (out, Some(sawthat_render::text::unescape(message, 200))),
        _ => {
            eprintln!("usage: screens <out-prefix> [demo message]");
            std::process::exit(2);
        }
    };

    for (name, orientation) in [
        ("horiz", Orientation::Horizontal),
        ("vert", Orientation::Vertical),
    ] {
        let mut framebuffer = Framebuffer::new();
        progress::draw_demo(&mut framebuffer, orientation, message.as_deref());
        let panel = |x: u32, y: u32| {
            let byte = framebuffer.as_slice()[((y * WIDTH + x) / 2) as usize];
            palette_index(if x.is_multiple_of(2) {
                byte >> 4
            } else {
                byte & 0x0F
            })
        };

        // The panel is mounted rotated: by 180 degrees when horizontal, 90 when vertical
        let (w, h) = match orientation {
            Orientation::Horizontal => (WIDTH, HEIGHT),
            Orientation::Vertical => (HEIGHT, WIDTH),
        };
        let pixels: Vec<u8> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| match orientation {
                Orientation::Horizontal => panel(WIDTH - 1 - x, HEIGHT - 1 - y),
                Orientation::Vertical => panel(y, HEIGHT - 1 - x),
            })
            .collect();

        let file = fs::File::create(format!("{out}_demo_{name}.png")).unwrap();
        let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Indexed);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_palette(PALETTE.concat());
        enc.write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
    }
}
