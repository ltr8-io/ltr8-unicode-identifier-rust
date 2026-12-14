//! A program that asks nothing of the library, for the size that the tables add to the others.
use std::hint::black_box;

fn main() {
    let text: String = std::env::args().nth(1).unwrap_or_default();
    println!("{}", black_box(text).len());
}
