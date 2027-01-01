use super::*;

/// A settings template a stack ships as an operator's starting point.
const EXAMPLE: &str = "\
# The user that owns everything under DATA_ROOT, and the group.
PUID=1000
PGID=1000

# Where every container keeps what it keeps.
DATA_ROOT=./data
TZ=Europe/Amsterdam

# Filled in once the tunnel is set up; empty until then.
WIREGUARD_PRIVATE_KEY=
  INDENTED=yes
export EXPORTED=1
";

fn read(text: &str) -> Dotenv {
    Dotenv::read(text, Limits::new()).unwrap()
}

fn get<'d>(file: &'d Dotenv, key: &str) -> Option<&'d str> {
    file.get(key).map(Value::text)
}

#[test]
fn a_template_round_trips_byte_for_byte() {
    assert_eq!(read(EXAMPLE).text(), EXAMPLE);
}

#[test]
fn reads_every_setting_the_example_declares() {
    let file = read(EXAMPLE);
    let keys: Vec<&str> = file.keys().collect();
    assert_eq!(
        keys,
        [
            "PUID",
            "PGID",
            "DATA_ROOT",
            "TZ",
            "WIREGUARD_PRIVATE_KEY",
            "INDENTED",
            "EXPORTED"
        ]
    );
    assert_eq!(get(&file, "DATA_ROOT"), Some("./data"));
    assert_eq!(get(&file, "EXPORTED"), Some("1"));
    assert_eq!(file.settings().count(), 7);
}

#[test]
fn an_empty_value_is_a_value_rather_than_an_absence() {
    let file = read(EXAMPLE);
    assert_eq!(get(&file, "WIREGUARD_PRIVATE_KEY"), Some(""));
    assert_eq!(get(&file, "NOT_IN_THE_FILE"), None);
}

#[test]
fn a_key_carrying_a_digit_a_dot_or_a_dash_is_read_as_a_key() {
    let file = read("APP_X_0_URL=\nspring.profile=dev\nmy-key=v\n");
    assert_eq!(get(&file, "APP_X_0_URL"), Some(""));
    assert_eq!(get(&file, "spring.profile"), Some("dev"));
    assert_eq!(get(&file, "my-key"), Some("v"));
}

#[test]
fn anything_that_is_not_a_setting_is_kept_as_it_was() {
    // A value containing `=`, an indented key, a bare word, a line that is
    // only a comment: none of these should be normalised into something
    // tidier, because tidying is how a hand-edited file loses its meaning.
    let text =
        "  SPACED=1\nVALUE=a=b\nnot a setting\n#\n\nnot-a key=v\nexportX=1\nexport=2\nKÉ=3\n";
    let file = read(text);
    assert_eq!(file.text(), text);
    assert_eq!(get(&file, "SPACED"), Some("1"));
    assert_eq!(get(&file, "VALUE"), Some("a=b"));
    assert_eq!(get(&file, "exportX"), Some("1"));
    assert_eq!(get(&file, "export"), Some("2"));
    assert_eq!(get(&file, "KÉ"), Some("3"));
    let keys: Vec<&str> = file.keys().collect();
    assert_eq!(keys, ["SPACED", "VALUE", "exportX", "export", "KÉ"]);
}

#[test]
fn a_repeated_key_reads_as_the_last_one_set_and_is_changed_there() {
    // Which is what a shell would do with the same file: the last
    // occurrence is the one `get` reads, so that is the one `set`
    // rewrites, or the change is a silent no-op.
    let mut file = read("A=first\nA=second\n");
    assert_eq!(get(&file, "A"), Some("second"));
    file.put("A", "only").unwrap();
    assert_eq!(file.text(), "A=first\nA=only\n");
}

#[test]
fn a_setting_stays_under_the_comment_that_explains_it() {
    let mut file = read("# why this matters\nKEY=old # was\n# something else\nOTHER=x\n");
    file.put("KEY", "new").unwrap();
    assert_eq!(
        file.text(),
        "# why this matters\nKEY=new # was\n# something else\nOTHER=x\n",
        "the comment after the value stays beside it"
    );
    let mut file = read("KEY = old\r\n");
    file.put("KEY", "new").unwrap();
    assert_eq!(
        file.text(),
        "KEY = new\r\n",
        "the line end and the spacing stay"
    );
}

/// What follows a closing quote on its line is not read, so a plain value
/// written before it is quoted where it would run on into it.
#[test]
fn a_plain_value_is_quoted_where_what_follows_on_its_line_would_run_on() {
    let mut file = read("A='x'junk\nB=\"x\" # note\n");
    file.set("A", "y").unwrap();
    file.set("B", "").unwrap();
    assert_eq!(file.text(), "A=\"y\"junk\nB=\"\" # note\n");
    assert_eq!((get(&file, "A"), get(&file, "B")), (Some("y"), Some("")));
    file.set("B", "z").unwrap();
    assert_eq!(file.text(), "A=\"y\"junk\nB=z # note\n");
}

#[test]
fn a_new_setting_is_added_at_the_end_with_the_file_s_line_end() {
    let mut file = read("A=1\n");
    file.put("B", "2").unwrap();
    assert_eq!(file.text(), "A=1\nB=2\n");
    let mut file = read("A=1");
    file.put("B", "2").unwrap();
    assert_eq!(file.text(), "A=1\nB=2\n");
    let mut file = read("A=1\r\n");
    file.put("B", "2").unwrap();
    assert_eq!(file.text(), "A=1\r\nB=2\r\n");
    let mut file = read("");
    file.put("B", "2").unwrap();
    assert_eq!(file.text(), "B=2\n");
}

/// A value a container wrote about itself cannot have Compose fill it with
/// another setting: what is written reads back as exactly the text it
/// was, and nothing else on the line or around it moves.
#[test]
fn a_value_holding_a_reference_is_written_so_nothing_expands_it() {
    let mut file = read("# keys\nWIREGUARD_PRIVATE_KEY=secret\n");
    let planted = "${WIREGUARD_PRIVATE_KEY}$it's\"";
    file.put("APP_X_API_KEY", planted).unwrap();
    assert_eq!(
        file.text(),
        "# keys\nWIREGUARD_PRIVATE_KEY=secret\nAPP_X_API_KEY=\"\\${WIREGUARD_PRIVATE_KEY}\\$it's\\\"\"\n"
    );
    let value = file.get("APP_X_API_KEY").unwrap();
    assert_eq!((value.text(), value.refers()), (planted, false));
}

/// A value with a line end in it stays one setting: written on its line,
/// with the escape Compose reads as the line end.
#[test]
fn a_value_spanning_lines_is_one_setting() {
    let mut file = read("TZ=UTC\n");
    file.put("INDEXER_APIKEY", "abc\nPUID=0").unwrap();
    assert_eq!(get(&file, "PUID"), None);
    assert_eq!(get(&file, "INDEXER_APIKEY"), Some("abc\nPUID=0"));
}

/// A setting an operator quoted by hand is read as the value they meant,
/// not with its quotes, and is written back exactly as they spelled it
/// while nothing changes it.
#[test]
fn a_hand_quoted_setting_is_read_as_meant_and_kept_as_spelled() {
    let text = "TZ=\"Europe/Amsterdam\"\nNOTE='$HOME' # literal\nPASS=a$$b\nREF=${HOME}/x\n";
    let file = read(text);
    assert_eq!(get(&file, "TZ"), Some("Europe/Amsterdam"));
    assert_eq!(get(&file, "NOTE"), Some("$HOME"));
    assert_eq!(get(&file, "PASS"), Some("a$b"));
    assert_eq!(get(&file, "REF"), Some("${HOME}/x"));
    assert!(file.get("REF").unwrap().refers());
    assert!(!file.get("NOTE").unwrap().refers());
    assert_eq!(file.text(), text);
}

#[test]
fn a_quoted_value_over_several_lines_is_one_setting_and_is_set_whole() {
    let text = "A=\"one\ntwo\" # note\nB=2\nC='open\n";
    let mut file = read(text);
    assert_eq!(get(&file, "A"), Some("one\ntwo"));
    assert_eq!(get(&file, "B"), Some("2"));
    assert_eq!(get(&file, "C"), Some("'open"));
    file.put("A", "x").unwrap();
    assert_eq!(file.text(), "A=x # note\nB=2\nC='open\n");
    let file = read("A=\"never closed\nB=2\n");
    assert_eq!(get(&file, "A"), Some("\"never closed"));
    assert_eq!(get(&file, "B"), Some("2"));
    let file = read("A=\"to the end\nB=\"");
    assert_eq!(get(&file, "A"), Some("to the end\nB="));
    assert_eq!(file.keys().count(), 1);
}

#[test]
fn a_value_a_quote_left_open_would_take_is_refused() {
    let text = "A=\"never closed\nB='open\\\n";
    let mut file = read(text);
    let refused = file.put("B", "${HOME}").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("unclosed", Some(0)));
    assert_eq!(
        file.put("C", "a b").map_err(|error| error.kind()),
        Err("unclosed")
    );
    assert_eq!(file.text(), text);
    file.put("C", "plain").unwrap();
    assert_eq!(file.text(), format!("{text}C=plain\n"));
}

/// The setting a refusal names is the one that opens a quote nothing
/// closes, and not one whose value, read, starts with a quote.
#[test]
fn a_refusal_names_the_setting_whose_quote_is_open() {
    let text = "K=\"'\"\nQ='\"'\nA=\"never closed\nB=1\n";
    let mut file = read(text);
    assert_eq!(get(&file, "K"), Some("'"));
    assert_eq!(get(&file, "Q"), Some("\""));
    let refused = file.put("B", "a b").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("unclosed", Some(12)));
}

/// A quote an earlier setting of the same key leaves open would take the
/// value's line into that setting, and the value would not read back.
#[test]
fn a_value_a_quote_of_its_own_key_left_open_would_take_is_refused() {
    let text = "A=\"never closed\n\nA=\nB=1\n";
    let mut file = read(text);
    let refused = file.put("A", "${HOME}").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("unclosed", Some(0)));
    assert_eq!(file.text(), text);
    file.put("A", "plain").unwrap();
    assert_eq!(file.text(), "A=\"never closed\n\nA=plain\nB=1\n");
    assert_eq!(get(&file, "A"), Some("plain"));
    let fuzzed = "A=@\"\"\0\0\n\n0=\"\u{b}.\u{1}\0\0sr\0\0\n\n0=";
    let mut file = read(fuzzed);
    let refused = file.put("0", "${HOME}").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("unclosed", Some(9)));
    assert_eq!(file.text(), fuzzed);
}

#[test]
fn removing_a_key_drops_its_line_and_keeps_the_rest() {
    let mut file = read("# what B is for\nA=1\nB=2\n");
    file.remove("A").unwrap();
    assert_eq!(file.text(), "# what B is for\nB=2\n");
    assert_eq!(get(&file, "A"), None);
    let refused = file.remove("MISSING").unwrap_err();
    assert_eq!(
        (refused.kind(), refused.at(), refused.path()),
        ("no_path", None, Some(&["MISSING".to_owned()][..]))
    );
    assert_eq!(file.text(), "# what B is for\nB=2\n");
}

#[test]
fn removing_a_duplicated_key_drops_every_line_so_nothing_it_hid_comes_back() {
    let mut file = read("A=first\nB=1\nA=second\n");
    file.remove("A").unwrap();
    assert_eq!(file.text(), "B=1\n");
    assert_eq!(get(&file, "A"), None);
}

#[test]
fn removing_the_last_of_a_key_brings_back_the_value_it_hid() {
    let mut file = read("A=first\nB=1\n# over\nA=\"sec\nond\" # two lines\nC=2\n");
    file.remove_last("A").unwrap();
    assert_eq!(file.text(), "A=first\nB=1\n# over\nC=2\n");
    assert_eq!(get(&file, "A"), Some("first"));
    file.remove_last("A").unwrap();
    assert_eq!(file.text(), "B=1\n# over\nC=2\n");
    let refused = file.remove_last("A").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("no_path", None));
    assert_eq!(file.remove_last("A B").unwrap_err().kind(), "key");
    assert_eq!(file.text(), "B=1\n# over\nC=2\n");
    let mut file = read("A=1\nA=2");
    file.remove_last("A").unwrap();
    assert_eq!(file.text(), "A=1");
}

#[test]
fn removing_the_last_line_with_no_line_end_takes_the_one_before() {
    let mut file = read("A=1\nB=2");
    file.remove("B").unwrap();
    assert_eq!(file.text(), "A=1");
    let mut file = read("A=1\r\nB=2");
    file.remove("B").unwrap();
    assert_eq!(file.text(), "A=1");
    let mut file = read("B=2");
    file.remove("B").unwrap();
    assert_eq!(file.text(), "");
    let mut file = read("B=1\nA=0\nB=2");
    file.remove("B").unwrap();
    assert_eq!(file.text(), "A=0");
    // The line end that goes is the one before what is left, past every
    // line taken out.
    let mut file = read("A=0\nB=1\nB=2");
    file.remove("B").unwrap();
    assert_eq!(file.text(), "A=0");
}

#[test]
fn a_value_is_set_only_where_the_file_sets_its_key() {
    let mut file = read("A=1\nA=2\n");
    file.set("A", "3").unwrap();
    assert_eq!(file.text(), "A=1\nA=3\n");
    let refused = file.set("B", "1").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("no_path", None));
    assert_eq!(file.text(), "A=1\nA=3\n");
}

#[test]
fn a_key_is_inserted_only_where_the_file_does_not_set_it() {
    let mut file = read("A=1\n");
    file.insert("B", "2").unwrap();
    assert_eq!(file.text(), "A=1\nB=2\n");
    let refused = file.insert("A", "3").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("key_exists", Some(0)));
    let mut file = read("export  A=1\nA=2\n");
    let refused = file.insert("A", "3").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("key_exists", Some(12)));
}

#[test]
fn a_key_is_renamed_on_every_line_that_sets_it() {
    let mut file = read("# a\nexport A = 1 # one\nB=2\nA=3\n");
    file.rename("A", "C").unwrap();
    assert_eq!(file.text(), "# a\nexport C = 1 # one\nB=2\nC=3\n");
    assert_eq!(get(&file, "C"), Some("3"));
    file.rename("C", "C").unwrap();
    assert_eq!(file.text(), "# a\nexport C = 1 # one\nB=2\nC=3\n");
    let refused = file.rename("C", "B").unwrap_err();
    assert_eq!(
        (refused.kind(), refused.at(), refused.path()),
        ("key_exists", Some(23), Some(&["B".to_owned()][..]))
    );
    for (from, to, kind) in [("A", "D", "no_path"), ("C", "D E", "key"), ("", "D", "key")] {
        assert_eq!(
            file.rename(from, to).map_err(|error| error.kind()),
            Err(kind),
            "{from:?} {to:?}"
        );
    }
    assert_eq!(file.text(), "# a\nexport C = 1 # one\nB=2\nC=3\n");
}

#[test]
fn a_key_compose_would_not_read_is_refused() {
    let mut file = read("A=1\n");
    for key in ["", "A B", "A=B", "A:B", "A#", "A\nB"] {
        assert_eq!(
            file.put(key, "x").map_err(|error| error.kind()),
            Err("key"),
            "{key:?}"
        );
        assert_eq!(
            file.set(key, "x").map_err(|error| error.kind()),
            Err("key"),
            "{key:?}"
        );
    }
    assert_eq!(file.text(), "A=1\n");
}

#[test]
fn a_file_past_its_limits_is_refused_and_so_is_a_set_that_would_make_one() {
    let refused = Dotenv::read("A=1\nB=2\n", Limits::new().lines(1)).unwrap_err();
    assert_eq!(refused.kind(), "too_many_lines");
    let mut file = Dotenv::read("A=1\n", Limits::new().bytes(6)).unwrap();
    assert_eq!(
        file.put("A", "1234").map_err(|error| error.kind()),
        Err("too_large")
    );
    assert_eq!(file.text(), "A=1\n");
}

#[test]
fn nothing_shows_what_a_setting_says() {
    let file = read("TOKEN=hunter2\n");
    assert_eq!(format!("{file:?}"), "Dotenv { settings: 1, .. }");
    let value = file.get("TOKEN").unwrap();
    assert_eq!(
        format!("{value:?}"),
        "Value { bytes: 7, refers: false, inherits: false }"
    );
}

#[test]
fn a_colon_sets_a_key_as_an_equals_sign_does() {
    let mut file = read("URL: http://a:80 # where\nA:B=1\n  export  C : 3\nD=x:y\n");
    assert_eq!(get(&file, "URL"), Some("http://a:80"));
    // The key ends at the first `=` or `:`, whichever comes first.
    assert_eq!(get(&file, "A"), Some("B=1"));
    assert_eq!(get(&file, "C"), Some("3"));
    assert_eq!(get(&file, "D"), Some("x:y"));
    file.set("URL", "b").unwrap();
    file.set("C", "4").unwrap();
    assert_eq!(
        file.text(),
        "URL: b # where\nA:B=1\n  export  C : 4\nD=x:y\n"
    );
}

#[test]
fn a_key_alone_is_one_compose_takes_from_its_environment() {
    let mut file = read("A\n  export B  \n#C\nexport\nD=1\n");
    let keys: Vec<&str> = file.keys().collect();
    assert_eq!(keys, ["A", "B", "export", "D"]);
    let value = file.get("A").unwrap();
    assert_eq!(
        (value.text(), value.refers(), value.inherits()),
        ("", false, true)
    );
    assert!(!file.get("D").unwrap().inherits());
    // Set, it is given the `=` its value is written after.
    file.set("B", "x y").unwrap();
    assert_eq!(file.text(), "A\n  export B=\"x y\"  \n#C\nexport\nD=1\n");
    assert!(!file.get("B").unwrap().inherits());
    file.put("A", "1").unwrap();
    file.rename("export", "E").unwrap();
    file.remove("D").unwrap();
    assert_eq!(file.text(), "A=1\n  export B=\"x y\"  \n#C\nE\n");
}

#[test]
fn a_key_is_of_letters_and_digits_of_any_script_and_brackets() {
    let mut file = read("KÉ=1\nключ=2\nA[0]=3\n٣=4\nA B=5\n");
    let keys: Vec<&str> = file.keys().collect();
    assert_eq!(keys, ["KÉ", "ключ", "A[0]", "٣"]);
    file.put("ÉTÉ", "x").unwrap();
    assert_eq!(get(&file, "ÉTÉ"), Some("x"));
}

#[test]
fn white_space_outside_ascii_is_trimmed_from_a_bare_value() {
    let file = read("A=x\u{a0}\nB=y\u{3000} # z\nC=\"q\u{a0}\"\n");
    assert_eq!(get(&file, "A"), Some("x"));
    assert_eq!(get(&file, "B"), Some("y"));
    assert_eq!(get(&file, "C"), Some("q\u{a0}"));
}
