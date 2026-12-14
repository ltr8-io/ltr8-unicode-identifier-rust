//! A program that normalizes with the dependency alone, for the part of the others' size that is
//! its tables and not this library's.
use unicode_normalization::UnicodeNormalization;

fn main() {
    let text: String = std::env::args().nth(1).unwrap_or_default();
    let nfc: String = text.nfc().collect();
    let nfkc: String = text.nfkc().collect();
    println!("{}", nfc.len() + nfkc.len());
}
