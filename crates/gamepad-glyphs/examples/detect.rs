//! Lists the connected controllers and the family each one is detected as. Press a button on a
//! pad to see its glyph's label; Ctrl+C to quit.
//!
//! ```text
//! cargo run -p gamepad-glyphs --example detect --features gilrs
//! ```

use gamepad_glyphs::{Button, Family, label};

fn main() {
    let mut gilrs = gilrs::Gilrs::new().expect("gilrs");
    for (_, pad) in gilrs.gamepads() {
        print_pad(&pad);
    }
    println!("press buttons (Ctrl+C to quit)…");
    loop {
        while let Some(event) = gilrs.next_event() {
            let pad = gilrs.gamepad(event.id);
            match event.event {
                gilrs::EventType::Connected => print_pad(&pad),
                gilrs::EventType::ButtonPressed(button, _) => {
                    let family = Family::from_gilrs(&pad);
                    match Button::from_gilrs(button) {
                        Some(b) => println!("{}: {} ({:?})", family.display_name(), label(family, b), b),
                        None => println!("{}: {button:?} (no glyph)", family.display_name()),
                    }
                }
                _ => {}
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn print_pad(pad: &gilrs::Gamepad<'_>) {
    let hex = |id: Option<u16>| id.map_or("----".to_string(), |id| format!("{id:04x}"));
    println!(
        "{} / {} [{}:{}] -> {}",
        pad.name(),
        pad.os_name(),
        hex(pad.vendor_id()),
        hex(pad.product_id()),
        Family::from_gilrs(pad).display_name()
    );
}
