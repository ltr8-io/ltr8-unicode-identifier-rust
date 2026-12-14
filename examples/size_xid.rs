//! A program that asks one property, to see what the linker keeps of the tables.
fn main() {
    let text: String = std::env::args().nth(1).unwrap_or_default();
    println!(
        "{}",
        text.chars().all(ltr8_unicode_identifier::is_xid_continue)
    );
}
