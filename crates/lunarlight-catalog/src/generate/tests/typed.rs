//! The files of the languages whose functions are in a type: Swift and Java.

use super::*;

/// The code of `english` in one file of `language`.
fn code_of(language: &str, file: &str, english: &str) -> String {
    let code = catalog(&written_in(language, file), english);
    code.code().unwrap()[0].text().to_owned()
}

#[test]
fn a_file_of_swift_answers_texts() {
    let code = code_of("swift", "../swift/shop/Messages.swift", PLAIN);
    assert!(Code::is_written(&code));
    assert_eq!(
        code,
        r#"// Code generated from `messages/en.toml` by `lunarlight-check messages --write`. DO NOT EDIT.
// swift-format-ignore-file

/// What this package says to a person, each message a function of its arguments
/// that answers its English, a private argument in it too. A test fails where
/// the crate's catalog says another thing.
enum Messages {
    /// Said on the
    /// door.
    static func closed() -> String {
        return "it's {closed}: \"until\" \\"
    }

    /// n
    static func count(_ count: Int64) -> String {
        return String(count)
    }

    /// n
    static func empty() -> String {
        return ""
    }

    /// n
    static func files(_ count: Int64, _ type: String) -> String {
        if count == 0 {
            return "no files"
        }
        if (count == 1 || count == -1) && type == "new" {
            return "{\(count) new file}"
        }
        if count != 1 && count != -1 && type == "old" {
            return "\(count) old files"
        }
        return "\(count): \(type)"
    }

    /// n
    static func loneOne(_ count: Int64) -> String {
        if count == 1 || count == -1 {
            return "a file"
        }
        return "files"
    }

    /// n
    static func string(_ str: String) -> String {
        return str
    }

    /// n
    static func told(_ because: String, _ strconv: String) -> String {
        return "\u{202e}\(because)\n\u{a0}\(strconv)"
    }
}
"#
    );
}

#[test]
fn a_file_of_java_answers_texts() {
    let file = "../jvm/shop/src/main/java/com/acme/shop/Messages.java";
    let code = code_of("java", file, PLAIN);
    assert!(Code::is_written(&code));
    assert_eq!(
        code,
        r#"// Code generated from `messages/en.toml` by `lunarlight-check messages --write`. DO NOT EDIT.
package com.acme.shop;

/**
 * What this package says to a person, each message a function of its arguments
 * that answers its English, a private argument in it too. A test fails where
 * the crate's catalog says another thing.
 * A message of no arguments is a constant.
 */
final class Messages {
    private Messages() {}

    /**
     * Said on the
     * door.
     */
    static final String CLOSED = "it's {closed}: \"until\" \\";

    /** n */
    static String count(long count) {
        return Long.toString(count);
    }

    /** n */
    static final String EMPTY = "";

    /** n */
    static String files(long count, String type) {
        if (count == 0L) {
            return "no files";
        }
        if ((count == 1L || count == -1L) && "new".equals(type)) {
            return "{" + Long.toString(count) + " new file}";
        }
        if (count != 1L && count != -1L && "old".equals(type)) {
            return Long.toString(count) + " old files";
        }
        return Long.toString(count) + ": " + type;
    }

    /** n */
    static String loneOne(long count) {
        if (count == 1L || count == -1L) {
            return "a file";
        }
        return "files";
    }

    /** n */
    static String string(String str) {
        return str;
    }

    /** n */
    static String told(String because, String strconv) {
        return "\u202e" + because + "\n\u00a0" + strconv;
    }
}
"#
    );
}

/// Words that would open a value, end the literal or begin an escape Java
/// reads before it reads the literal, each beside a value.
#[test]
fn no_words_of_a_message_become_code() {
    let english = r#"
[a]
note = "n"
message = '''\\({$x}) "\\\\u0022 $\{x\} \\u000a{$x}"'''
arguments.x = { kind = "text", shown = "public", holds = "name" }

[b]
note = "n"
message = "\\\\\u202e\U0001f600\U000e0041\u0001"
"#;
    let swift = code_of("swift", "Messages.swift", english);
    let java = code_of("java", "src/main/java/shop/Messages.java", english);
    for (code, lines) in [
        (
            &swift,
            [
                r#"return "\\(\(x)) \"\\\\u0022 ${x} \\u000a\(x)\"""#,
                r#"return "\\\u{202e}😀\u{e0041}\u{1}""#,
            ],
        ),
        (
            &java,
            [
                r#"return "\\(" + x + ") \"\\\\u0022 ${x} \\u000a" + x + "\"";"#,
                r#"static final String B = "\\\u202e😀\udb40\udc41\u0001";"#,
            ],
        ),
    ] {
        for line in lines {
            assert!(code.contains(line), "{line}\n{code}");
        }
    }
}

/// Two numbers beside each other are two texts and no sum.
#[test]
fn numbers_of_java_are_not_added() {
    let english = "[a]\nnote = \"n\"\n\
                   message = \"{$x :integer useGrouping=never}{$y :integer useGrouping=never}\"\n\
                   arguments.x = { kind = \"whole\", shown = \"public\" }\n\
                   arguments.y = { kind = \"whole\", shown = \"public\" }\n";
    let code = code_of("java", "src/main/java/shop/Messages.java", english);
    assert!(
        code.contains("return Long.toString(x) + Long.toString(y);"),
        "{code}"
    );
}

#[test]
fn a_name_swift_or_java_keeps_is_written_beside_it() {
    let one = |id: &str, argument: &str| {
        format!(
            "[{id}]\nnote = \"n\"\nmessage = \"{{${argument}}}!\"\n\
             arguments.{argument} = {{ kind = \"text\", shown = \"public\", holds = \"name\" }}\n"
        )
    };
    let english = [
        one("default", "in"),
        one("await", "self"),
        one("new", "long"),
        one("to_string", "wait"),
        one("notify", "true"),
        "[shop.is_new]\nnote = \"n\"\nmessage = \"m\"\n".to_owned(),
    ]
    .concat();
    let swift = code_of("swift", "Messages.swift", &english);
    for line in [
        "func default_(_ in_: String)",
        "return \"\\(in_)!\"",
        "func await_(_ self_: String)",
        "func new(_ long: String)",
        "func toString(_ wait: String)",
        "func notify(_ true_: String)",
    ] {
        assert!(swift.contains(line), "{line}\n{swift}");
    }
    let java = code_of("java", "src/main/java/shop/Messages.java", &english);
    for line in [
        "String default_(String in)",
        "return in + \"!\";",
        "String await(String self)",
        "String new_(String long_)",
        "return long_ + \"!\";",
        // Every class has a method of these names from `Object`, and an
        // argument is named as one all the same.
        "String toString_(String wait)",
        "String notify_(String true_)",
        "static final String SHOP_IS_NEW = \"m\";",
    ] {
        assert!(java.contains(line), "{line}\n{java}");
    }
}

/// Java reads an escape in a comment too, where `\u002a\u002f` ends it.
#[test]
fn no_note_of_a_message_ends_its_comment() {
    let english = r#"
[a]
note = '''\u002a\u002f */ {@link A} <b> & ```x``` "q"'''
message = "m"

[b]
note = "a\u202eb\u0085"
message = "m"
"#;
    let java = code_of("java", "src/main/java/shop/Messages.java", english);
    for doc in [
        "/** &#x5c;u002a&#x5c;u002f *&#x2f; {&#x40;link A} &#x3c;b&#x3e; &#x26; ```x``` \"q\" */",
        "/** a&#x202e;b */",
    ] {
        assert!(java.contains(doc), "{doc}\n{java}");
    }
    let swift = code_of("swift", "Messages.swift", english);
    for doc in [
        "    /// \\u002a\\u002f */ {@link A} <b> & \\`\\`\\`x\\`\\`\\` \"q\"\n",
        "    /// a\\u{202e}b\n",
    ] {
        assert!(swift.contains(doc), "{doc}\n{swift}");
    }
}

#[test]
fn a_file_is_named_after_a_type_its_language_can_have() {
    let refused = |language: &str, file: &str, what: &str| {
        let found = catalog(&written_in(language, file), "").code();
        let found = found.unwrap_err();
        let said: Vec<_> = found.iter().map(ToString::to_string).collect();
        assert_eq!(said, [format!("catalog.toml: {file}: {what}")]);
    };
    for file in [
        "messages.swift",
        "shop/String.swift",
        "Self.swift",
        "My-Messages.swift",
        "Messages.java",
        "Messagesswift",
        ".swift",
        "Messages.swift/",
    ] {
        let what = "the file is not named after a type Swift can have, as Messages.swift is";
        refused("swift", file, what);
    }
    for file in [
        "Messages.java",
        "shop/Messages.java",
        "src/main/java/Messages.java",
        "src/java/shop/Messages.java",
        "src/main/kotlin/shop/Messages.java",
        "src/main/java/shop/new/Messages.java",
        "src/main/java/My-Shop/Messages.java",
        "src/main/java/shop/messages.java",
        "src/main/java/shop/Long.java",
        "src/main/java/shop/Messages.swift",
    ] {
        let what = "the file is not a class in a package of Java's, \
                    as src/main/java/shop/Messages.java is";
        refused("java", file, what);
    }
    let swift = code_of("swift", "shop/ShopTexts2.swift", "");
    assert!(swift.ends_with("\nenum ShopTexts2 {\n}\n"), "{swift}");
    // The innermost of the directories that end as those of a source set do.
    for (file, package) in [
        ("src/test/java/shop/Texts.java", "shop"),
        ("src/a/java/src/main/java/b/c/Texts.java", "b.c"),
        ("src/main/java/shop/java/Texts.java", "shop.java"),
    ] {
        let java = code_of("java", file, "");
        let head = format!("\npackage {package};\n");
        assert!(java.contains(&head), "{java}");
        assert!(java.contains("\nfinal class Texts {\n    private Texts() {}\n}\n"));
    }
}
