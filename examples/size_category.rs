//! A program that asks `General_Category` and `Bidi_Class` alone, as ltr8-internet does.
fn main() {
    let text: String = std::env::args().nth(1).unwrap_or_default();
    for c in text.chars() {
        println!(
            "{:?} {:?}",
            ltr8_unicode_identifier::general_category(c),
            ltr8_unicode_identifier::bidi_class(c)
        );
    }
}
