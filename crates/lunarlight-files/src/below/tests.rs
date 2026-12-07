use super::*;
use lunarlight_glob::Error as Left;

#[test]
fn a_path_below_is_its_segments_and_one_stepping_out_is_refused() {
    let below = Below::new("config/service/kept.json").unwrap();
    assert_eq!(below.segments(), ["config", "service", "kept.json"]);
    assert_eq!(below.parents(), ["config", "service"]);
    assert_eq!(below.name(), "kept.json");
    assert_eq!(below.as_str(), "config/service/kept.json");
    for (outside, left) in [
        ("/etc/passwd", Left::Absolute),
        ("C:/Windows", Left::Absolute),
        ("config/../../etc", Left::Parent),
        ("..", Left::Parent),
        ("a/..", Left::Parent),
        ("a\\b", Left::Backslash),
    ] {
        assert_eq!(Below::new(outside), Err(Error::Leaves(left)), "{outside}");
    }
}

#[test]
fn empty_and_dot_segments_are_passed_over_and_one_file_is_left() {
    let below = Below::new("./a//b/").unwrap();
    assert_eq!(below.segments(), ["a", "b"]);
    assert_eq!(below.to_string(), "a/b");
    let alone = Below::new("kept").unwrap();
    assert_eq!(alone.parents(), [] as [String; 0]);
    assert_eq!(alone.name(), "kept");
    for nothing in ["", ".", "./", ".//.", "./././"] {
        assert_eq!(Below::new(nothing), Err(Error::Empty), "{nothing:?}");
    }
    assert_eq!(Below::new("//"), Err(Error::Leaves(Left::Absolute)));
    assert_eq!(
        Below::new("a:b"),
        Err(Error::Leaves(Left::Absolute)),
        "a drive, as Windows reads it"
    );
}

#[test]
fn a_name_with_dots_is_a_name_and_not_a_step() {
    let below = Below::new("...").unwrap();
    assert_eq!(below.segments(), ["..."]);
    assert_eq!(Below::new("..a/b..").unwrap().segments(), ["..a", "b.."]);
}

#[test]
fn a_nul_is_refused_at_the_segment_it_is_in() {
    assert_eq!(Below::new("a/b\0c"), Err(Error::Nul { at: 1 }));
    assert_eq!(Below::new("./\0"), Err(Error::Nul { at: 0 }));
}

#[test]
fn any_name_a_unix_file_system_takes_is_taken_by_default() {
    for name in [
        "CON",
        "ab:c",
        "trailing.",
        "space ",
        "ünïcode",
        "\u{7f}",
        "a|b",
    ] {
        assert_eq!(
            Below::new(name).map(|below| below.name().to_owned()),
            Ok(name.to_owned()),
            "{name:?}"
        );
    }
    assert_eq!(Names::default(), Names::Any);
    assert_eq!("a/b".parse::<Below>(), Below::new("a/b"));
}

#[test]
fn a_portable_name_is_one_every_file_system_takes() {
    for kept in [
        "kept.json",
        "GET +payments+{id}",
        "2026-12-05",
        ".hidden",
        "a b",
        "CONSOLE",
        "COM",
        "COM10",
        "LPTx",
        "x.CON",
        &"a".repeat(MOST_SEGMENT_BYTES),
    ] {
        assert!(Below::with(kept, Names::Portable).is_ok(), "{kept}");
    }
}

#[test]
fn a_name_another_file_system_refuses_is_not_portable() {
    for refused in [
        "trailing.",
        "space ",
        "a<b",
        "a>b",
        "a:b",
        "a\"b",
        "a|b",
        "a?b",
        "a*b",
        "tab\there",
        "\u{7f}",
        "ünïcode",
        &"a".repeat(MOST_SEGMENT_BYTES.saturating_add(1)),
    ] {
        assert_eq!(
            Below::with(&format!("ok/{refused}"), Names::Portable),
            Err(Error::Unportable { at: 1 }),
            "{refused:?}"
        );
    }
}

#[test]
fn a_name_windows_gives_a_device_is_not_portable_in_any_case_or_with_any_ending() {
    for device in [
        "CON",
        "con",
        "Prn",
        "AUX",
        "NUL",
        "nul.txt",
        "NUL.tar.gz",
        "COM1",
        "com0",
        "LPT9",
        "lpt1.log",
        "CONIN$",
        "conout$",
        "CON .txt",
        "AUX  .x",
    ] {
        assert_eq!(
            Below::with(device, Names::Portable),
            Err(Error::Unportable { at: 0 }),
            "{device:?}"
        );
    }
}

#[test]
fn the_first_refusal_in_order_is_the_one_given() {
    assert_eq!(
        Below::with("a/\0/CON", Names::Portable),
        Err(Error::Nul { at: 1 })
    );
    assert_eq!(
        Below::with("CON/\0", Names::Portable),
        Err(Error::Unportable { at: 0 })
    );
    assert_eq!(
        Below::with("../CON", Names::Portable),
        Err(Error::Leaves(Left::Parent))
    );
}
