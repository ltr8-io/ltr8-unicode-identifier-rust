use alloc::string::String;
use alloc::vec::Vec;

/// What a write appends to: a `String`, or a `Vec<u8>` that takes the text's UTF-8 octets.
///
/// Neither can fail, so a write that is refused appends nothing and one that is not appends all of
/// its text. The trait is sealed: no other type implements it.
pub trait Sink: sealed::Append {}

impl Sink for String {}

impl Sink for Vec<u8> {}

pub(crate) mod sealed {
    use alloc::string::String;
    use alloc::vec::Vec;

    /// How the library appends to a sink. It is in a module no caller can name, so the trait is
    /// sealed.
    pub trait Append {
        /// Appends the text.
        fn append(&mut self, text: &str);
    }

    impl Append for String {
        fn append(&mut self, text: &str) {
            self.push_str(text);
        }
    }

    impl Append for Vec<u8> {
        fn append(&mut self, text: &str) {
            self.extend_from_slice(text.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::sealed::Append;

    #[test]
    fn a_string_and_octets_take_the_same_text() {
        let mut text = String::from("a");
        let mut octets = Vec::from(*b"a");
        for sink in [&mut text as &mut dyn Append, &mut octets] {
            sink.append("/\u{e9}");
        }
        assert_eq!(text, "a/\u{e9}");
        assert_eq!(octets, "a/\u{e9}".as_bytes());
    }
}
