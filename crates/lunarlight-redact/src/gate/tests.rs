use lunarlight_encoding::{encode_base64, encode_base64url, encode_hex};
use lunarlight_secret::Secret;

use lunarlight_testkit::{escaping_secret as secret, kept_secrets, long_secret};

use super::*;
use crate::spelling::Spelling;
use crate::testing::looks;

fn gate() -> Gate {
    Gate::new(&kept_secrets()).unwrap()
}

fn escaped(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[test]
fn a_secret_is_found_however_it_is_written() {
    let secret = secret();
    let hex = |bytes: &str| encode_hex(bytes.as_bytes());
    let form = lunarlight_encoding::percent::form(secret.as_bytes());
    let lines = encode_base64(format!("a longer text with {secret} in it").as_bytes());
    let (first, second) = lines.split_at(30);
    let xml = "hunt&#x2F;er&#43;2&amp;&quot;é &lt;&apos;\\\n=x";
    for text in [
        secret.clone(),
        escaped(&secret),
        escaped(&secret).replace('/', "\\/").replace('é', "\\u00E9"),
        form.clone(),
        form.replace('+', "%20").replace("%2B", "+"),
        escaped(&encode_base64(escaped(&secret).as_bytes())),
        xml.to_owned(),
        xml.replace("&#x2F;", "&#X2f;").replace("=x", "=x&gt;"),
        format!("/path/{}", encode_base64url(secret.as_bytes())),
        format!("/pat/{}", encode_base64url(secret.as_bytes())),
        format!("/pa/{}", encode_base64url(secret.as_bytes())),
        format!("/p/{}", encode_base64url(secret.as_bytes())),
        format!("{first}\r\n{second}"),
        format!("{}a", encode_base64url(format!("{secret}.").as_bytes())),
        hex(&secret),
        format!("a{}", hex(&secret).to_uppercase()),
    ] {
        assert!(gate().finds(format!("<{text}>").as_bytes()), "{text}");
    }
    for text in [
        "",
        "hunter2",
        "\\",
        "\\u12",
        "\\ud800",
        "%",
        "%zz",
        "&",
        "&#;",
        "&no;",
        "&#x110000;",
    ] {
        assert!(!gate().finds(text.as_bytes()), "{text}");
    }
    assert!(!Gate::new(&[]).unwrap().finds(b"text"));
}

#[test]
fn a_secret_is_found_in_every_spelling() {
    let secret = secret();
    for spelling in Spelling::ALL {
        let written = spelling.of(&secret);
        assert!(
            gate().finds(format!("before {written} after").as_bytes()),
            "{}",
            spelling.name()
        );
    }
}

#[test]
fn a_secret_of_whitespace_is_read_as_json_writes_it() {
    let gate = Gate::new(&[Secret::new("a\tb\rc")]).unwrap();
    assert!(gate.finds(b"a\\tb\\rc"));
}

#[test]
fn a_blank_secret_is_left_out() {
    let gate = Gate::new(&[Secret::new(" \t"), Secret::new("\u{a0}")]).unwrap();
    assert!(!gate.finds(b"a \t b\xc2\xa0"));
    assert_eq!(format!("{gate:?}"), "Gate { secrets: 0, .. }");
}

#[test]
fn a_gate_says_how_many_secrets_it_holds_and_not_which() {
    let shown = format!("{:?}", gate());
    assert_eq!(shown, "Gate { secrets: 2, .. }");
    assert!(!shown.contains("long"));
}

#[test]
fn a_checked_text_is_the_text_and_a_leak_says_nothing_of_the_secret() {
    let checked = gate().check("nothing here").unwrap();
    assert_eq!(checked.as_str(), "nothing here");
    assert_eq!(checked.as_ref(), "nothing here");
    assert_eq!(checked.to_string(), "nothing here");
    assert_eq!(serde_json::to_string(&checked).unwrap(), "\"nothing here\"");
    assert_eq!(checked.clone().into_string(), "nothing here");

    let leak = gate().check(&format!("a {}", secret())).unwrap_err();
    assert_eq!(leak, Leak);
    assert_eq!(leak.kind(), "leak");
    assert_eq!(leak.to_string(), "the text holds a known secret");
    assert_eq!(format!("{leak:?}"), "Leak");
}

#[test]
fn a_text_is_redacted_before_it_is_checked() {
    let redactor = Redactor::builder()
        .known(vec![Secret::new(long_secret())])
        .build()
        .unwrap();
    let text = format!("a {} b", long_secret());
    assert_eq!(
        gate().redacted(&redactor, &text).unwrap().as_str(),
        "a [REDACTED] b"
    );
    let encoded = format!("a {} b", encode_base64(long_secret().as_bytes()));
    assert_eq!(gate().redacted(&redactor, &encoded), Err(Leak));
}

/// `text` as UTF-16 in the order `bytes` writes a unit in.
fn utf16(text: &str, bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    text.encode_utf16().flat_map(bytes).collect()
}

#[test]
fn a_secret_is_found_as_utf_16_writes_it_in_either_order_and_at_either_byte() {
    for secret in [secret(), "日本hunter2".to_owned()] {
        let gate = Gate::new(&[Secret::new(secret.clone())]).unwrap();
        for bytes in [u16::to_le_bytes, u16::to_be_bytes] {
            let written = utf16(&secret, bytes);
            for before in [&b""[..], b"x", b"xy"] {
                let text = [before, &written, b"z"].concat();
                assert!(gate.finds(&text), "{text:?}");
                // What `powershell -EncodedCommand` takes.
                assert!(gate.finds(encode_base64(&text).as_bytes()), "{text:?}");
            }
        }
    }
    // Two characters of Latin in a row are in any bytes, and say nothing.
    let short = Gate::new(&[Secret::new("ab")]).unwrap();
    assert!(!short.finds(b"a\0b\0"));
    assert!(short.finds(b"a\0b\0c\0"));
    assert!(short.finds(b"\0a\0b\0c"));
    assert_eq!(from_utf16(Rc::from(&b"a\0b\0cd\0e\0"[..])).count(), 0);
}

#[test]
fn a_secret_is_found_as_quoted_printable_writes_it() {
    let gate = Gate::new(&[Secret::new("hunter2=é")]).unwrap();
    for text in [
        "hunter2=3D=C3=A9",
        "hunter2=3d=c3=a9",
        "hun=\r\nter2=3D=C3=A9",
        "hun=\nter2=3D=C3=A9",
        "hun=\rter2=3D=C3=A9",
        "hun= \t\r\nter2=3D=C3=A9",
    ] {
        assert!(gate.finds(text.as_bytes()), "{text:?}");
    }
    for text in [
        "hun= ter2=3D=C3=A9",
        "hunter2=3=C3=A9",
        "hunter2=3D=C3",
        "=",
    ] {
        assert!(!gate.finds(text.as_bytes()), "{text:?}");
    }
}

#[test]
fn a_secret_broken_over_lines_is_found() {
    let gate = Gate::new(&[Secret::new("hunter2 hunter3")]).unwrap();
    let hex = encode_hex(b"hunter2 hunter3");
    let (first, second) = hex.split_at(7);
    for text in [
        "hunter2 hun\nter3".to_owned(),
        "hunter2 hun\r\nter3".to_owned(),
        // The blank at the break is of the secret, and in the next it is not.
        "hunter2 \nhunter3".to_owned(),
        "  hunter2 hunt  \r\n \t er3\t".to_owned(),
        "hunter2 hun\\nter3".to_owned(),
        format!("{first}\n{second}"),
        // The line before has digits of its own, and an odd number of them.
        format!("{}\n{first}\r\n{second}", "a".repeat(31)),
    ] {
        assert!(gate.finds(text.as_bytes()), "{text:?}");
    }
    assert!(!gate.finds(b"hunter2 hun ter3"));
}

/// A run of each line is read from the same place of its own, as it is
/// where the lines are not joined.
#[test]
fn hexadecimal_is_read_line_by_line_as_well_as_across_lines() {
    let gate = Gate::new(&[Secret::new("abcd")]).unwrap();
    assert!(gate.finds(b"f6162\nf6364"));
    assert!(gate.finds(b"6162\n6364"));
}

#[test]
fn a_reading_is_another_text_than_the_one_read_and_is_made_once() {
    let all = |text: &[u8]| {
        let readings = readings(text, 100, &STRICT).map(|(reading, _)| reading);
        readings.collect::<Vec<_>>()
    };
    assert_eq!(all(b"xyz"), [b""; 0]);
    assert_eq!(all(b"a=b%zz&no;\n"), [b""; 0]);
    assert_eq!(all(b"a\\/b"), [b"a/b"]);
    assert_eq!(
        all(b"a&amp;b\\/c"),
        [b"a&amp;b/c".to_vec(), b"a&b\\/c".to_vec()]
    );
    // Four places of Base64 and two of hexadecimal, for a run long enough.
    assert_eq!(readings(b"61626364", 8, &STRICT).count(), 6);
    assert_eq!(readings(b"61626364", 9, &STRICT).count(), 0);
}

#[test]
fn a_reading_that_held_nothing_is_read_again_only_deeper() {
    let mut read = Read::new(1);
    assert!(!read.holds(b"a", 0, false));
    read.keep(b"a".to_vec(), 1, false);
    assert!(read.holds(b"a", 0, false) && read.holds(b"a", 1, false));
    assert!(!read.holds(b"a", 2, false) && !read.holds(b"b", 0, false));
    read.keep(b"a".to_vec(), 2, false);
    assert!(read.holds(b"a", 2, false));
    // One byte is kept, and then the rest of the room and no more.
    read.keep(vec![b'b'; Read::MOST], 1, false);
    assert!(!read.holds(&[b'b'; Read::MOST], 1, false));
    read.keep(vec![b'b'; Read::MOST - 1], 1, false);
    assert!(read.holds(&[b'b'; Read::MOST - 1], 1, false));
    read.keep(b"c".to_vec(), 1, false);
    assert!(!read.holds(b"c", 1, false));
    // What is read as a plain text is looked through for less than what bytes say.
    let mut read = Read::new(1);
    read.keep(b"a".to_vec(), 1, true);
    assert!(read.holds(b"a", 1, true) && !read.holds(b"a", 1, false));
    read.keep(b"a".to_vec(), 0, false);
    assert!(read.holds(b"a", 1, true) && read.holds(b"a", 0, false));
    assert!(!read.holds(b"a", 1, false));
    read.keep(b"b".to_vec(), 1, false);
    assert!(read.holds(b"b", 1, true) && !read.holds(b"b", 2, true));
}

#[test]
fn a_gap_with_a_break_in_it_may_be_a_fold_and_any_other_is_the_secrets_own() {
    let holds = |text: &str, secret: &str| {
        let gate = Gate::new(&[Secret::new(secret)]).unwrap();
        gate.finds(text.as_bytes())
    };
    for (text, secret) in [
        ("x pass  \n\t word", "pass word"),
        ("pa\rss\n word y", "pass word"),
        ("pass\nword", "pass\tword"),
        ("a password b", "pass\nword\n"),
        ("pass  word", "\npass \nword"),
        ("a\n pass \n", "  pass  "),
        ("a\t pass  b", " pass "),
        // The first place its signs stand at is not the secret, and the next is.
        ("a b ab\n", "ab"),
    ] {
        assert!(holds(text, secret), "{text:?}");
    }
    for (text, secret) in [
        ("pass  word\n", "pass word"),
        ("pa ss word\n", "pass word"),
        ("pass wo\n", "pass word"),
        ("a pass b\n", "  pass"),
        ("a pass b\n", "pass  "),
        ("apass\n", " pass"),
        ("passb\na", "pass "),
    ] {
        assert!(!holds(text, secret), "{text:?}");
    }
}

/// What a gate reads is a stranger's, so twice as much of it is twice the work,
/// whatever it is made of: bytes are counted, those of each reading and of the
/// blanks an escape is followed by, and not seconds.
#[test]
fn twice_the_text_is_twice_the_work_of_a_gate() {
    let gate = Gate::new(&[Secret::new("hunter2hunter2")]).unwrap();
    for line in [
        " an ordinary line of text\n",
        "  aHVudGVyMWh1bnRlcjFodW50ZXIxaHVudGVyMQ\n",
        "  6162636465666768\n",
        " =41%41&#65;\\u0041+ab=\n",
        "=\n       ",
        "=       ",
    ] {
        let folded = |times: usize| line.repeat(times);
        let nested = |times: usize| {
            let text = encode_base64(line.repeat(times).as_bytes());
            let lines = text.as_bytes().chunks(38).map(String::from_utf8_lossy);
            let lines: Vec<_> = lines.map(|line| format!("  {line}\n")).collect();
            lines.concat()
        };
        for text in [&folded as &dyn Fn(usize) -> String, &nested] {
            let work = |times| {
                let text = text(times);
                looks(|| assert!(!gate.finds(text.as_bytes())))
            };
            let (once, twice) = (work(60), work(120));
            assert!(twice < once * 5 / 2, "{line:?} {once} {twice}");
        }
    }
}

/// How many bytes the readings of `text` hold, each made in the order `within` makes
/// them and read no deeper than it reads them.
fn made(text: &[u8], depth: usize, pass: &Pass, read: &mut Read) -> usize {
    let Some(left) = depth.checked_sub(1) else {
        return 0;
    };
    let mut bytes = 0_usize;
    for (reading, _) in readings(&mended(text, pass.joins), 14, pass) {
        bytes = bytes.saturating_add(reading.len());
        if !read.holds(&reading, left, false) {
            bytes = bytes.saturating_add(made(&reading, left, pass, read));
            read.keep(reading, left, false);
        }
    }
    bytes
}

/// Each way to read a text is one more for each reading of it, so a way too many is
/// a cost for whoever lets a stranger write the text. These are the costliest mixes of
/// escapes and breaks known, without UTF-16 and with it, at about 250 and 900 times
/// their length.
#[test]
fn a_text_of_every_encoding_is_read_no_more_than_so_many_times_its_length() {
    let escapes = [
        "=41",
        "%41",
        "&#65;",
        "\\u0041",
        "+",
        "=\n  ",
        "\n  ",
        "=\n",
        "%4\n  1",
        "\\",
        "&",
        "=",
        "%",
        " ",
        "aHVu",
        "6162",
        "\\u00\n 41",
        "&amp;",
        "\\n",
        "%0A",
        "=3D",
        "%25",
        "\\\\",
    ];
    let units = [
        "a\0b\0c\0",
        "%61%00",
        "=61=00",
        "\n",
        "%4\n1",
        "=\n",
        "\\",
        "=4\n1",
        "\0",
        "%00",
        "&#0;",
        "a",
        "%25",
        "=3D",
        "+",
        "\\u0000",
        "aHVu",
    ];
    for (pieces, times, more, most) in [(&escapes[..], 340, 642, 270), (&units[..], 110, 507, 930)]
    {
        let mut at = 1;
        let mut text = String::new();
        for _ in 0..300 {
            at = (at * times + more) % 1009;
            text += pieces[at % pieces.len()];
        }
        let read = |pass| {
            made(
                text.as_bytes(),
                MOST_LAYERS,
                pass,
                &mut Read::new(text.len()),
            )
        };
        let bytes: usize = PASSES.iter().map(read).sum();
        assert!(bytes < text.len() * most, "{bytes} of {}", text.len());
    }
}

/// A secret of `n` blanks and one sign more than that, but for the blank at `hole`.
fn with_a_hole(n: usize, hole: usize) -> String {
    format!(
        "{}a{}a",
        "a ".repeat(hole),
        "a ".repeat(n.saturating_sub(hole))
    )
}

/// The signs of such secrets are at nearly every place of a text that repeats them, and
/// a stranger may write both. What is looked at is as much more as the text is longer,
/// and no more for longer secrets, wherever it is that they and the text are not the
/// same, and where several of them are found in turn, at one end or not.
#[test]
fn secrets_that_repeat_themselves_are_each_looked_for_once_at_each_sign() {
    /// What the secrets and the text that repeats them are, by how long a secret is.
    type Written = fn(usize) -> (Vec<String>, String);
    let cases: [Written; 8] = [
        |n| (vec!["a".repeat(n + 1)], "a".repeat(n) + " "),
        |n| {
            let secret = "a ".repeat(n).trim().to_owned();
            (vec![secret], "a ".repeat(n - 1) + " ")
        },
        |n| (vec![with_a_hole(n, n / 2)], "a ".to_owned()),
        |n| (vec![" ".to_owned() + &"a".repeat(n)], "a".to_owned()),
        |n| (vec!["a".repeat(n) + " "], "a".to_owned()),
        // Two that end at each place together.
        |n| {
            let secrets = vec![with_a_hole(n, n / 4), with_a_hole(n, n / 2)];
            (secrets, "a ".to_owned())
        },
        // And two that do not.
        |n| {
            let secrets = vec![with_a_hole(n, n / 4), with_a_hole(n + 5, n / 2)];
            (secrets, "a ".to_owned())
        },
        |n| {
            let secrets = (1..=5).map(|one| with_a_hole(n + one % 2, n * one / 6));
            (secrets.collect(), "a ".to_owned())
        },
    ];
    for (case, written) in cases.iter().enumerate() {
        let work = |long: usize, signs: usize| {
            let (secrets, part) = written(long);
            let text = &part.repeat(signs)[..signs];
            let secrets: Vec<_> = secrets.into_iter().map(Secret::new).collect();
            let gate = Gate::new(&secrets).unwrap();
            looks(|| assert!(!gate.holds(text.as_bytes(), |_, _, _| true)))
        };
        let once = work(200, 4000);
        // The text, and a gap at most of its signs: less would say that nothing is counted.
        assert!(once > 4000 + 1500, "{case} {once}");
        assert!(work(200, 8000) < once * 5 / 2, "{case}");
        assert!(work(400, 4000) < once * 5 / 4, "{case}");
    }
}

#[test]
fn a_short_secret_is_broken_at_its_own_blanks_or_with_each_break_read_alike() {
    let finds = |secret: &str, text: &str| {
        let gate = Gate::new(&[Secret::new(secret)]).unwrap();
        gate.finds(text.as_bytes())
    };
    let encoded = encode_base64(b"to\nb\ne");
    let twice = format!("to\nb\ne+ {}", encode_base64(b"to\nb\ne "));
    for (secret, text) in [
        ("to be", "to \n\nbe"),
        ("to be", "to\n  be"),
        ("日本 語日", "a\n日本\n語日\nb"),
        ("theme", "close the\n  menu"),
        ("to be", "to%20\nbe"),
        ("to be", &encoded),
        ("to be", "1+1 to\n  be"),
        ("theme", "1+1 the\n  me"),
        // A reading that held nothing as a plain text is read again as what bytes say.
        ("to be", &twice),
        ("12345\n", "a 12345 b"),
        ("to befo", "to\nbefo"),
        ("日本 語日本語", "日本\n語日本語"),
    ] {
        assert!(finds(secret, text), "{text:?}");
    }
    for (secret, text) in [
        ("to be", "to\nb\ne"),
        ("to be", "to \n  b\n e"),
        ("日本 語日", "日本\n語\n日"),
        ("to be", "1+1 to\nb\ne"),
        ("to be", "%2B&amp;\\/ to\n b\n e"),
    ] {
        assert!(!finds(secret, text), "{text:?}");
    }
}
