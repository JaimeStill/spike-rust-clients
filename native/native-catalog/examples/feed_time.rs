//! How long the fonts take to resolve, as the composition root resolves them before the window opens: the desktop
//! portal, the system's collection, and every stack of the shipped sets.
//! `cargo run --release -p native-catalog --example feed_time`; unset `DBUS_SESSION_BUS_ADDRESS` for no portal.
use std::time::Instant;

fn main() {
    let start = Instant::now();
    let desktop = native_catalog::desktop();
    let asked = start.elapsed();
    let themes = native_catalog::Themes::read(Vec::new()).unwrap_or_else(|it| panic!("{it}"));
    let mut fonts = native_catalog::Fonts::read(&[], desktop.clone());
    let feed = fonts.feed(themes.stacks());
    let all = start.elapsed();
    let bytes: usize = feed
        .stacks
        .iter()
        .flat_map(|it| &it.faces)
        .map(|it| it.data.len())
        .sum();
    println!(
        "{desktop:?}: portal {asked:?}, all {all:?}, {} stacks, {bytes} bytes of faces",
        feed.stacks.len()
    );
}
