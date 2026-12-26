use lunarlight_moth::Keyed;

use super::*;

/// The files of `language`'s client of an operation whose requests each
/// name a key, one whose may, and one asked with none, each read by its
/// grammar where the tests have one.
fn asked(language: Language, path: &str) -> String {
    let contract = [
        Operation::post("pay", "/payments")
            .doc("Pays.")
            .keyed(Keyed::Required),
        Operation::post("note", "/notes").keyed(Keyed::Optional),
        Operation::delete("clear", "/notes").doc("Clears."),
    ]
    .into_iter()
    .try_fold(Contract::new(), Contract::with)
    .unwrap();
    let files = Client::new(language).files(&contract).unwrap();
    if language != Language::Python {
        assert_eq!(unread(language, &files), Vec::<String>::new());
    }
    text(&files, path).to_owned()
}

/// What each client says of an operation whose requests each name a key,
/// and of one whose may.
const EACH: &str = "Each request names an `Idempotency-Key`, the same where it is sent again, which what sends it adds.";
const MAY: &str = "A request may name an `Idempotency-Key`, the same where it is sent again, which what sends it adds.";

#[test]
fn each_client_says_of_an_operation_that_its_requests_name_a_key() {
    for (language, path, mark) in [
        (Language::Rust, "client.rs", "    /// "),
        (Language::TypeScript, "client.ts", "   * "),
        (Language::Php, "Client.php", "     * "),
        (Language::Python, "client.py", "        "),
    ] {
        let client = asked(language, path);
        let pays = client.find("Pays.").unwrap();
        let each = client.find(&format!("\n{mark}{EACH}\n")).unwrap();
        assert!(pays < each, "{path}");
        assert_eq!(client.matches(EACH).count(), 1, "{path}");
        assert_eq!(client.matches(MAY).count(), 1, "{path}");
        assert_eq!(client.matches("Idempotency-Key").count(), 2, "{path}");
    }
}
