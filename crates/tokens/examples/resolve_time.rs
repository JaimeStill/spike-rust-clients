//! How long resolving one scheme takes, which decides whether a resolved theme is worth keeping
//! (C14). Run it in release: `cargo run --release -p native-tokens --example resolve_time`.
//!
//! It times [`Sets::resolve`] for each shipped palette and scheme: merging the chain, working
//! out every unstated step, and the check. Reading the shipped files is timed apart.

use std::hint::black_box;
use std::time::Instant;

use native_tokens::{Choice, Scheme, Sets};

const ROUNDS: u32 = 200;

fn main() -> Result<(), native_tokens::Notice> {
    let start = Instant::now();
    let sets = Sets::shipped()?;
    println!("reading the 7 shipped sets: {:?}", start.elapsed());
    let mut slowest = std::time::Duration::ZERO;
    for palette in ["zen", "everforest", "github", "catppuccin"] {
        for scheme in [Scheme::Light, Scheme::Dark] {
            let choice = Choice {
                palette,
                ..Choice::default()
            };
            let start = Instant::now();
            for _ in 0..ROUNDS {
                black_box(sets.resolve(black_box(&choice), scheme));
            }
            let each = start.elapsed() / ROUNDS;
            slowest = slowest.max(each);
            println!("{palette} {scheme:?}: {each:?} a resolve, mean of {ROUNDS}");
        }
    }
    println!("slowest: {slowest:?}");
    Ok(())
}
