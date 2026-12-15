//! Composition root: the only place that names adapters.
#![forbid(unsafe_code)]

use adapters::SystemClock;

fn main() {
    println!("{}", app::greeting(&SystemClock));
}
