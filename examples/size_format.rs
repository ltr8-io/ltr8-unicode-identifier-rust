//! A program that reads an identifier with the default profile and format.
use ltr8_unicode_identifier::{IdentifierFormat, IdentifierProfile};

fn main() {
    let text: String = std::env::args().nth(1).unwrap_or_default();
    let format = IdentifierFormat::builder()
        .profile(IdentifierProfile::builder().build().unwrap())
        .build()
        .unwrap();
    println!("{:?}", format.read(&text).map(|v| v.len()));
}
