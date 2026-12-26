//! A child that begins as one of ours does, and says whether the descriptor of the number it was given is open to it.

fn main() {
    native_lifecycle::child::begin();
    let number = std::env::args().nth(1).unwrap_or_default();
    let is_open = std::path::Path::new("/dev/fd").join(number).exists();
    println!("{}", if is_open { "open" } else { "closed" });
}
