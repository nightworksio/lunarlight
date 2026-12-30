use lunarlight_said::Whole;

use super::*;

/// A reader's two kinds of fault: one a limit, one not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Fault {
    TooLarge,
    Magic,
}

impl Fault {
    const fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge => Message::plain("acme.too_large", "the bytes are too many"),
            Self::Magic => Message::plain("acme.magic", "the bytes are no archive"),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.message(), f)
    }
}

impl Says for Fault {
    fn said(&self) -> Said<'_> {
        self.message().into()
    }
}

impl ByteReason for Fault {
    fn name(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::Magic => "magic",
        }
    }

    fn is_limit(self) -> bool {
        self == Self::TooLarge
    }

    fn placed(at: usize, fault: &Self) -> Message<'_> {
        let at: Whole = at.into();
        Message::new("acme.at_byte", format!("byte {at}: {fault}"))
            .public("at", at)
            .public("fault", fault.said())
    }
}

#[test]
fn a_refusal_says_its_kind_its_count_and_whether_a_limit_was_passed() {
    let refusal = ByteRefusal::new(Fault::Magic, 9);
    assert_eq!(refusal.reason(), Fault::Magic);
    assert_eq!(refusal.kind(), "magic");
    assert_eq!(refusal.at(), 9);
    assert!(!refusal.is_limit());
    assert!(ByteRefusal::new(Fault::TooLarge, 0).is_limit());
    assert_eq!(refusal.to_string(), "byte 9: the bytes are no archive");
    assert_eq!(
        refusal.said().json(),
        r#"{"id":"acme.at_byte","arguments":{"at":9,"fault":{"id":"acme.magic","arguments":{}}}}"#
    );
    assert_eq!(format!("{refusal:?}"), "Error { kind: Magic, at: 9 }");
    assert_eq!(refusal, ByteRefusal::new(Fault::Magic, 9));
    assert_ne!(refusal, ByteRefusal::new(Fault::Magic, 8));
    let error: &dyn std::error::Error = &refusal;
    assert!(error.source().is_none());
}
