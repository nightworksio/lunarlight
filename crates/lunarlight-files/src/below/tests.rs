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
fn a_name_every_platform_takes_is_taken_in_any_script() {
    for kept in [
        "kept.json",
        "a b",
        ".hidden",
        "COM10",
        "x.CON",
        "ünïcödé.txt",
        "naïve café.md",
        "日本語",
        "Ελληνικά.pdf",
        "שלום",
        // A letter written whole, and as a letter and its accent: two
        // names, and each is taken.
        "\u{e9}",
        "e\u{301}",
        // A family of three is three people and the marks that join them.
        "\u{1f469}\u{200d}\u{1f469}\u{200d}\u{1f467}.png",
        "می\u{200c}خواهم",
        // The marks that say a direction and turn none.
        "\u{200e}a\u{200f}b\u{61c}",
        // What looks like a name Windows refuses and is none to it.
        "a\u{ff1a}b",
        "\u{ff23}\u{ff2f}\u{ff2e}",
        "a\u{2215}b",
        "trailing\u{a0}",
        "trailing\u{3000}",
        // The characters on either side of each one refused.
        "\u{7e}",
        "\u{a0}",
        "\u{2027}",
        "\u{202f}",
        "\u{2065}",
        "\u{206a}",
        "\u{feff}",
        &"a".repeat(MOST_SEGMENT_BYTES),
        // 85 letters of three bytes each are 255 bytes.
        &"日".repeat(85),
    ] {
        let below = Below::with(&format!("ok/{kept}"), Names::Everywhere);
        assert_eq!(below.as_ref().map(Below::name), Ok(kept), "{kept:?}");
    }
}

#[test]
fn a_name_some_platform_misreads_or_none_shows_is_refused_on_every_one() {
    for refused in [
        // What Windows refuses in a name, a drive and a stream among it.
        "a<b",
        "a>b",
        "a:b",
        "C:",
        "file.txt:stream",
        "a\"b",
        "a|b",
        "a?b",
        "a*b",
        // What it drops from the end of one.
        "trailing.",
        "space ",
        "...",
        // Its devices, in any case and with any ending.
        "CON",
        "con.txt",
        "NUL.tar.gz",
        "Aux",
        "COM1",
        "lpt9.log",
        "LPT\u{b9}",
        "CONIN$",
        "CON .txt",
        // The controls, ASCII's and those above them.
        "tab\there",
        "line\nend",
        "\u{1}",
        "\u{1f}",
        "\u{7f}",
        "a\u{80}b",
        "a\u{85}b",
        "a\u{9f}b",
        // What ends a line.
        "a\u{2028}b",
        "a\u{2029}b",
        // What turns the direction of what follows it.
        "photo\u{202e}gpj.exe",
        "a\u{202a}b",
        "a\u{202b}b",
        "a\u{202c}b",
        "a\u{202d}b",
        "a\u{2066}b",
        "a\u{2067}b",
        "a\u{2068}b",
        "a\u{2069}",
        // One byte more than the longest name, in either script.
        &"a".repeat(MOST_SEGMENT_BYTES.saturating_add(1)),
        &"日".repeat(86),
        &format!("{}a", "日".repeat(85)),
    ] {
        assert_eq!(
            Below::with(&format!("ok/{refused}"), Names::Everywhere),
            Err(Error::Unportable { at: 1 }),
            "{refused:?}"
        );
    }
    // A separator is none of a name's: it parts the path or leaves it.
    for (outside, left) in [
        ("a\\b", Left::Backslash),
        ("C:/x", Left::Absolute),
        ("/a", Left::Absolute),
        ("a/../../b", Left::Parent),
    ] {
        assert_eq!(
            Below::with(outside, Names::Everywhere),
            Err(Error::Leaves(left)),
            "{outside}"
        );
    }
    assert_eq!(
        Below::with("a/\0/CON", Names::Everywhere),
        Err(Error::Nul { at: 1 })
    );
    assert_eq!(
        Below::with("a/CON/\0", Names::Everywhere),
        Err(Error::Unportable { at: 1 })
    );
}

#[test]
fn each_rule_of_names_takes_what_the_stricter_one_does() {
    for name in [
        "kept.json",
        "GET +payments+{id}",
        ".hidden",
        "a b",
        "CONSOLE",
        "ünïcode",
        "CON",
        "ab:c",
        "a\u{202e}b",
        "a\u{85}b",
        "trailing.",
        &"日".repeat(86),
    ] {
        let taken = |names: Names| Below::with(name, names).is_ok();
        assert!(taken(Names::Any), "{name:?}");
        assert!(
            !taken(Names::Portable) || taken(Names::Everywhere),
            "{name:?}"
        );
    }
    // The three are three: a name of another script is not portable, and
    // a device's is a name to Unix alone.
    let taken = |name: &str, names: Names| Below::with(name, names).is_ok();
    assert!(taken("café", Names::Everywhere) && !taken("café", Names::Portable));
    assert!(taken("CON", Names::Any) && !taken("CON", Names::Everywhere));
    // Read as Windows parts a path, a name is still held to the rule
    // asked for.
    let both = Reading::new()
        .names(Names::Everywhere)
        .separators(Separators::Both);
    assert_eq!(
        Below::with("a\\caf\u{e9}", both).map(|below| below.as_str().to_owned()),
        Ok("a/caf\u{e9}".to_owned())
    );
    assert_eq!(
        Below::with("a\\b\u{202e}", both),
        Err(Error::Unportable { at: 1 })
    );
    assert!(Below::with("a\\b\u{202e}", Separators::Both).is_ok());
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

#[test]
fn a_backslash_parts_a_path_only_where_it_is_read_as_windows_reads_one() {
    for (path, segments) in [
        ("templates\\body.md", &["templates", "body.md"][..]),
        ("a/b\\c", &["a", "b", "c"]),
        (".\\a\\\\b\\", &["a", "b"]),
        ("a\\.\\b", &["a", "b"]),
        ("résumé\\café.md", &["résumé", "café.md"]),
    ] {
        let below = Below::with(path, Separators::Both).unwrap();
        assert_eq!(below.segments(), segments, "{path:?}");
        assert_eq!(below.as_str(), segments.join("/"), "{path:?}");
        assert_eq!(
            Below::with(path, Separators::Slash).map(|_| ()),
            Err(Error::Leaves(Left::Backslash)),
            "{path:?}"
        );
    }
    assert_eq!(Separators::default(), Separators::Slash);
    assert_eq!(Reading::default(), Reading::new());
    assert_eq!(
        Reading::from(Separators::Both),
        Reading::new().separators(Separators::Both)
    );
    assert_eq!(
        Reading::from(Names::Portable),
        Reading::new().names(Names::Portable)
    );
    assert_eq!(
        Separators::PLATFORM,
        if cfg!(windows) {
            Separators::Both
        } else {
            Separators::Slash
        }
    );
}

#[test]
fn a_path_read_as_windows_reads_one_never_climbs_or_starts_at_a_root() {
    for (outside, left) in [
        ("..\\secret", Left::Parent),
        ("a\\..\\..\\b", Left::Parent),
        ("a\\..", Left::Parent),
        ("a/..\\b", Left::Parent),
        ("\\secret", Left::Absolute),
        ("\\\\server\\share\\file", Left::Absolute),
        ("\\\\?\\C:\\Windows", Left::Absolute),
        ("\\\\.\\PhysicalDrive0", Left::Absolute),
        ("\\??\\C:\\Windows", Left::Absolute),
        ("C:\\Windows", Left::Absolute),
        ("C:Windows", Left::Absolute),
        ("c:", Left::Absolute),
        ("/etc/passwd", Left::Absolute),
    ] {
        assert_eq!(
            Below::with(outside, Separators::Both),
            Err(Error::Leaves(left)),
            "{outside:?}"
        );
    }
}

#[test]
fn a_path_read_as_windows_reads_one_holds_only_names_windows_takes() {
    for (path, at) in [
        ("CON", 0),
        ("a\\con.txt", 1),
        ("a\\NUL\\b", 1),
        ("COM1", 0),
        ("lpt9.log", 0),
        ("COM¹", 0),
        ("lpt³.txt", 0),
        ("CONIN$", 0),
        ("a\\b:c", 1),
        ("a\\file.txt:secret", 1),
        ("a\\file::$DATA", 1),
        (".. \\secret", 0),
        ("...\\secret", 0),
        ("a\\b.", 1),
        ("a\\b ", 1),
        ("a\\b<c", 1),
        ("a\\b|c", 1),
        ("a\\b?c", 1),
        ("a\\b*c", 1),
        ("a\\b\"c", 1),
        ("a\\tab\there", 1),
        ("a\\\u{1}", 1),
    ] {
        assert_eq!(
            Below::with(path, Separators::Both),
            Err(Error::Unportable { at }),
            "{path:?}"
        );
    }
    for kept in [
        "CONSOLE",
        "COM10",
        "COM⁴",
        "x.CON",
        "ünïcode",
        "\u{7f}",
        ".hidden",
    ] {
        assert!(Below::with(kept, Separators::Both).is_ok(), "{kept:?}");
    }
    assert_eq!(
        Below::with(
            "a\\ünïcode",
            Reading::new()
                .names(Names::Portable)
                .separators(Separators::Both)
        ),
        Err(Error::Unportable { at: 1 })
    );
    assert_eq!(
        Below::with("a\\b\0", Separators::Both),
        Err(Error::Nul { at: 1 })
    );
}

#[test]
fn a_device_numbered_by_a_superscript_is_not_portable_either() {
    for device in ["COM¹", "com²", "LPT³.txt"] {
        assert_eq!(
            Below::with(device, Names::Portable),
            Err(Error::Unportable { at: 0 }),
            "{device:?}"
        );
    }
    assert!(Below::with("COM¹", Names::Any).is_ok());
}

#[test]
fn the_directory_itself_is_read_where_it_is_meant() {
    for root in [".", "./", ".//.", "./././"] {
        assert_eq!(Below::or_root(root, Names::Any), Ok(None), "{root:?}");
        assert_eq!(Below::new(root), Err(Error::Empty), "{root:?}");
    }
    for root in [".\\", ".\\.\\", ".\\/."] {
        assert_eq!(Below::or_root(root, Separators::Both), Ok(None), "{root:?}");
        assert_eq!(
            Below::or_root(root, Separators::Slash),
            Err(Error::Leaves(Left::Backslash)),
            "{root:?}"
        );
    }
    assert_eq!(Below::or_root("", Names::Any), Err(Error::Empty));
    assert_eq!(
        Below::or_root("./a/b", Names::Any),
        Ok(Some(Below::new("a/b").unwrap()))
    );
    for outside in ["..", "/", "C:", "\\\\?\\C:\\"] {
        assert!(
            Below::or_root(outside, Separators::Both).is_err(),
            "{outside:?}"
        );
    }
    assert_eq!(
        Below::or_root("./CON", Names::Portable),
        Err(Error::Unportable { at: 0 })
    );
}

#[test]
fn a_drive_that_passing_over_a_dot_leaves_first_leaves_in_every_reading() {
    let readings = [
        Reading::new(),
        Reading::new().names(Names::Portable),
        Reading::new().separators(Separators::Both),
        Reading::new()
            .names(Names::Portable)
            .separators(Separators::Both),
    ];
    for reading in readings {
        for hidden in ["./C:/Windows", ".//./c:x", "./C:x", "././/C:", "./z:/./a"] {
            assert_eq!(
                Below::with(hidden, reading),
                Err(Error::Leaves(Left::Absolute)),
                "{hidden} read as {reading:?}"
            );
            assert_eq!(
                Below::or_root(hidden, reading),
                Err(Error::Leaves(Left::Absolute)),
                "{hidden} read as {reading:?}"
            );
        }
    }
    // Read as Windows parts a path, a `\` hides one as a `/` does.
    for hidden in [".\\C:\\Windows", ".\\.\\c:x", "./.\\C:"] {
        assert_eq!(
            Below::with(hidden, Separators::Both),
            Err(Error::Leaves(Left::Absolute)),
            "{hidden}"
        );
    }
    // A colon that is no drive's, and a drive's that is not first, are
    // part of a name where any name is taken.
    for (kept, path) in [
        ("./ab:c", "ab:c"),
        ("./a/C:x", "a/C:x"),
        ("./:c", ":c"),
        ("./1:x", "1:x"),
    ] {
        let below = Below::new(kept).unwrap();
        assert_eq!(below.as_str(), path, "{kept}");
    }
    // It leaves before a segment is looked at, and before a path of
    // nothing is said to be one.
    assert_eq!(Below::new("./C:/\0"), Err(Error::Leaves(Left::Absolute)));
    assert_eq!(
        Below::with("./C:/CON", Names::Portable),
        Err(Error::Leaves(Left::Absolute))
    );
    assert_eq!(Below::new("./"), Err(Error::Empty));
    assert_eq!(Below::or_root("./", Names::Any), Ok(None));
}

#[test]
fn a_path_below_read_again_from_what_it_is_written_as_is_itself() {
    for path in [
        "./a//b/./c/",
        "a",
        "./ab:c",
        "./a/C:x",
        ".hidden/...",
        "./:c",
        "caf\u{e9}/\u{65e5}",
    ] {
        let below = Below::new(path).unwrap();
        assert_eq!(Below::new(below.as_str()), Ok(below), "{path}");
    }
    let written = Below::with("a\\.\\b", Separators::Both).unwrap();
    assert_eq!(Below::new(written.as_str()), Ok(written));
}
