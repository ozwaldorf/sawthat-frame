//! Render the posters on the firmware's demo screen from album art, as miniatures of the
//! horizontal layout in the stored image format.
//!
//! Usage: posters <covers> <crates/firmware/assets/posters>
//!
//! `covers` holds a JPEG per concert, named like `santana_2012.jpg`: the cover the frame picks,
//! of the album released closest to but not after the concert.

use std::{env, fs, path::Path};

use sawthat_render::{
    ConcertInfo, HORIZ_SIZE, Renderer, concerts::format_date, decode_jpeg, primary_color,
};

/// Concerts shown: cover file name, band, date (DD-MM-YYYY), venue
const POSTERS: [(&str, &str, &str, &str); 6] = [
    (
        "santana_2012",
        "Santana",
        "27-07-2012",
        "SPAC, Saratoga, NY",
    ),
    (
        "primus_2014",
        "Primus",
        "24-10-2014",
        "The Palace Theatre, Albany, NY",
    ),
    (
        "billy_strings_2017",
        "Billy Strings",
        "14-07-2017",
        "Grey Fox",
    ),
    ("korn_2022", "Korn", "20-03-2022", "MVP Arena, Albany, NY"),
    ("atmosphere_2025", "Atmosphere", "07-02-2025", "Empire Live"),
    ("phish_2025", "Phish", "25-07-2025", "SPAC, Saratoga, NY"),
];

/// Poster size: three across the portrait screen
const SIZE: (u32, u32) = (135, 162);

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, covers, out] = args.as_slice() else {
        eprintln!("usage: posters <covers> <crates/firmware/assets/posters>");
        std::process::exit(2);
    };
    let renderer = Renderer::new();
    let (w, h) = SIZE;

    for (name, band_name, date, venue) in POSTERS {
        let cover = fs::read(Path::new(covers).join(format!("{name}.jpg"))).unwrap();
        let src = decode_jpeg(&cover).expect("decode");
        let color = primary_color(&src, &renderer.adjuster);
        let date = format_date(date);
        let info = ConcertInfo {
            band_name,
            date: &date,
            venue,
        };
        let stored =
            renderer.render_scaled(&src, &color, &info, w, h, w as f32 / HORIZ_SIZE.0 as f32);
        let file = Path::new(out).join(format!("{}.IMG", name.to_uppercase()));
        fs::write(&file, &stored).unwrap();
        println!("{} ({} bytes)", file.display(), stored.len());
    }
}
