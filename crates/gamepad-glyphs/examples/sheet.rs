//! Writes every glyph of every family into one PNG-ready SVG contact sheet and, with the
//! `raster` feature, a PNG next to it.
//!
//! ```text
//! cargo run -p gamepad-glyphs --example sheet --features raster -- sheet.png
//! ```

use gamepad_glyphs::{Button, Family, Style, glyph, raster};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "sheet.png".to_string());
    let style = Style::default();
    let cell = 112.0;
    let rows = Family::ALL.len() as f32;
    let cols = Button::ALL.len() as f32;
    let (w, h) = (cols * cell, rows * cell);
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="#3a3f4b"/>"##
    );
    for (row, family) in Family::ALL.into_iter().enumerate() {
        for (col, button) in Button::ALL.into_iter().enumerate() {
            let icon = glyph(family, button, &style);
            let scale = 0.9_f32.min(96.0 / icon.width);
            let x = col as f32 * cell + (cell - icon.width * scale) / 2.0;
            let y = row as f32 * cell + (cell - icon.height * scale) / 2.0;
            // Nested `<svg>` keeps each glyph's own viewBox.
            let inner = icon.svg.replacen(
                "<svg ",
                &format!(r#"<svg x="{x}" y="{y}" width="{}" height="{}" "#, icon.width * scale, icon.height * scale),
                1,
            );
            let inner = inner.replacen(r#"width="{}" height="64" "#.replace("{}", &icon.width.to_string()).as_str(), "", 1);
            svg.push_str(&inner);
        }
    }
    svg.push_str("</svg>");
    let sheet = gamepad_glyphs::Glyph { svg, width: w, height: h };
    let image = raster::render(&sheet, h as u32).expect("render");
    let file = std::fs::File::create(&out).expect("create");
    write_png(file, &image);
    println!("{out}: {}x{}", image.width, image.height);
}

/// A minimal PNG writer (stored deflate blocks), so the example needs no image crate.
fn write_png(mut file: std::fs::File, image: &raster::Image) {
    use std::io::Write;
    let mut raw = Vec::new();
    for row in image.rgba.chunks(image.width as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut zlib = vec![0x78, 0x01];
    for (i, chunk) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        zlib.push(last as u8);
        let len = chunk.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&image.width.to_be_bytes());
    ihdr.extend_from_slice(&image.height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    file.write_all(b"\x89PNG\r\n\x1a\n").unwrap();
    for (kind, data) in [(b"IHDR", ihdr), (b"IDAT", zlib), (b"IEND", Vec::new())] {
        file.write_all(&(data.len() as u32).to_be_bytes()).unwrap();
        let mut body = kind.to_vec();
        body.extend_from_slice(&data);
        file.write_all(&body).unwrap();
        file.write_all(&crc32(&body).to_be_bytes()).unwrap();
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
