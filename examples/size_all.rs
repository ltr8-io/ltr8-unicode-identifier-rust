//! A program that asks every question of the library, for the size of every table.
use ltr8_unicode_identifier::{
    Base, IdentifierFormat, IdentifierProfile, Normalization, RestrictionLevel, Script, Unicode,
    UnicodeVersion, bidi_class, general_category, is_default_ignorable, is_id_continue,
    is_id_start, is_pattern_whitespace, is_virama, is_whitespace, is_xid_continue, is_xid_start,
    joiner_permitted, joining_type,
};

fn main() {
    let text: String = std::env::args().nth(1).unwrap_or_default();
    let profile = IdentifierProfile::builder()
        .continue_base(Base::Id)
        .normalization(Normalization::NfkcCasefold)
        .build()
        .unwrap();
    let format = IdentifierFormat::builder()
        .profile(profile.clone())
        .build()
        .unwrap();
    println!("{:?}", format.read(&text).map(|v| v.len()));
    for c in text.chars() {
        println!(
            "{:?}",
            (
                is_xid_start(c),
                is_xid_continue(c),
                is_id_start(c),
                is_id_continue(c),
                is_default_ignorable(c),
                is_whitespace(c),
                is_pattern_whitespace(c),
                is_virama(c),
                joining_type(c),
                general_category(c),
                bidi_class(c),
                Script::of(c),
            )
        );
    }
    for version in UnicodeVersion::ALL {
        let unicode = Unicode::of(*version);
        println!("{}", unicode.skeleton(&text));
        println!("{:?}", unicode.restriction_level(&text));
        println!(
            "{}",
            unicode.admits(RestrictionLevel::HighlyRestrictive, &text)
        );
        println!("{:?}", unicode.first_collision([&text, "abc"]));
    }
    println!(
        "{}",
        text.char_indices().any(|(i, _)| joiner_permitted(&text, i))
    );
}
