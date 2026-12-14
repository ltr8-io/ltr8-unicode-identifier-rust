//! A program that reads an identifier with the default profile and parser.
use ltr8_unicode_identifier::{IdentifierParser, IdentifierProfile};

fn main() {
    let text: String = std::env::args().nth(1).unwrap_or_default();
    let parser = IdentifierParser::builder(IdentifierProfile::builder().build().unwrap())
        .build()
        .unwrap();
    println!("{:?}", parser.parse(&text).map(|v| v.len()));
}
