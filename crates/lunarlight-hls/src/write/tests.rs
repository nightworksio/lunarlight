use super::*;
use crate::{Limits, Options, read};

const PROXY: &str = "https://proxy.example/fetch?u=";

fn through_proxy(address: &Address) -> Option<String> {
    address
        .resolved()
        .map(|whole| format!("{PROXY}{}", whole.len()))
}

fn options() -> Options {
    Options::new().address("https://origin.example/a/main.m3u8")
}

#[test]
fn segment_and_key_addresses_go_through_the_proxy_and_nothing_else_changes() {
    let text = "#EXTM3U\r\n#EXT-X-VERSION:3\r\n\r\n#EXT-X-KEY:METHOD=AES-128,URI=\"key?k=1\",IV=0x1\r\n#EXTINF:6.0,\r\nhls1/main/0.ts?a=1&b=2\r\n#EXTINF:6.0,\r\n  /abs/1.ts  \r\n# a comment URI=\"left.ts\"\n#ext-x-map:URI=\"left.mp4\"\n#EXTINF:6.0,\nlast.ts";
    let playlist = read(text.as_bytes(), &options()).unwrap();
    let written = playlist.rewrite(through_proxy).unwrap();
    assert_eq!(
        written,
        format!(
            "#EXTM3U\r\n#EXT-X-VERSION:3\r\n\r\n#EXT-X-KEY:METHOD=AES-128,URI=\"{PROXY}32\",IV=0x1\r\n#EXTINF:6.0,\r\n{PROXY}47\r\n#EXTINF:6.0,\r\n  {PROXY}31  \r\n# a comment URI=\"left.ts\"\n#ext-x-map:URI=\"left.mp4\"\n#EXTINF:6.0,\n{PROXY}32"
        )
    );
}

#[test]
fn an_address_given_back_as_it_was_written_gives_back_the_text() {
    let text = "#EXTM3U\n#EXT-X-DEFINE:NAME=\"b\",VALUE=\"x/\"\n#EXT-X-MAP:URI=\"{$b}init.mp4\"\n#EXTINF:1,\n {$b}s.ts\n";
    let playlist = read(text.as_bytes(), &options()).unwrap();
    let kept = playlist.rewrite(|_| None).unwrap();
    assert_eq!(kept, text);
    let same = playlist.rewrite(|address| Some(text[address.span()].to_owned()));
    let refused = same.unwrap_err();
    assert_eq!((refused.kind(), refused.line()), ("bad_replacement", 3));
    let replaced = playlist
        .rewrite(|address| Some(address.reference().to_owned()))
        .unwrap();
    assert_eq!(
        replaced,
        "#EXTM3U\n#EXT-X-DEFINE:NAME=\"b\",VALUE=\"x/\"\n#EXT-X-MAP:URI=\"x/init.mp4\"\n#EXTINF:1,\n x/s.ts\n"
    );
}

#[test]
fn only_an_address_that_reads_back_as_itself_is_written() {
    let text = "#EXTM3U\n#EXT-X-MAP:URI=\"i\"\n#EXTINF:1,\ns\n";
    let playlist = read(text.as_bytes(), &options()).unwrap();
    let attribute = |new: &'static str| {
        playlist.rewrite(move |address| (address.role() == Role::Attribute).then(|| new.to_owned()))
    };
    let line = |new: &'static str| {
        playlist.rewrite(move |address| (address.role() == Role::Segment).then(|| new.to_owned()))
    };
    for bad in ["", "a\"b", "a\nb", "a\rb", "a\tb", "{$a}", "a\u{85}"] {
        assert_eq!(
            attribute(bad).unwrap_err().kind(),
            "bad_replacement",
            "{bad:?}"
        );
    }
    for bad in ["", "#x", " x", "x ", "a\nb", "{$v}"] {
        assert_eq!(line(bad).unwrap_err().kind(), "bad_replacement", "{bad:?}");
    }
    assert!(attribute(" a#b {$ ").is_ok());
    assert!(line("a\"b c").is_ok());
    assert_eq!(attribute("").unwrap_err().line(), 2);
}

#[test]
fn a_variant_s_line_is_rewritten_as_a_line() {
    let text = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv.m3u8\n";
    let playlist = read(text.as_bytes(), &options()).unwrap();
    assert_eq!(
        playlist
            .rewrite(|_| Some("#v".to_owned()))
            .unwrap_err()
            .kind(),
        "bad_replacement"
    );
    assert_eq!(
        playlist.rewrite(|_| Some("w.m3u8".to_owned())).unwrap(),
        "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nw.m3u8\n"
    );
}

#[test]
fn a_rewrite_is_held_to_the_bytes_it_was_read_within() {
    let text = "#EXTM3U\n#EXTINF:1,\na\n#EXTINF:1,\nb\n";
    let limits = |bytes| Options::new().limits(Limits::default().bytes(bytes).lines(9).expanded(0));
    let playlist = read(text.as_bytes(), &limits(text.len() + 2)).unwrap();
    assert_eq!(
        playlist.rewrite(|_| Some("aa".to_owned())),
        Ok("#EXTM3U\n#EXTINF:1,\naa\n#EXTINF:1,\naa\n".to_owned())
    );
    // Where an address ends the text, the rewrite may reach the limit.
    let ended = text.trim_end();
    let playlist = read(ended.as_bytes(), &limits(ended.len() + 2)).unwrap();
    assert_eq!(
        playlist.rewrite(|_| Some("aa".to_owned())),
        Ok("#EXTM3U\n#EXTINF:1,\naa\n#EXTINF:1,\naa".to_owned())
    );
    let tight = read(text.as_bytes(), &limits(text.len() + 1)).unwrap();
    let error = tight.rewrite(|_| Some("aa".to_owned())).unwrap_err();
    assert_eq!(
        (error.reason(), error.line()),
        (
            Kind::TooLarge {
                limit: text.len() + 1
            },
            5
        )
    );
    let exact = read(text.as_bytes(), &limits(text.len())).unwrap();
    let first = exact.rewrite(|address| (address.line() == 3).then(|| "aa".to_owned()));
    let error = first.unwrap_err();
    assert_eq!(
        (error.kind(), error.at(), error.line()),
        ("too_large", 20, 3)
    );
    let early = read(text.as_bytes(), &limits(text.len() + 4)).unwrap();
    let long = early.rewrite(|address| (address.line() == 3).then(|| "a".repeat(6)));
    assert_eq!(long.unwrap_err().line(), 3);
    // An address that is too long by itself is refused where it starts,
    // before the rest of the text is copied.
    let longer = early.rewrite(|address| (address.line() == 3).then(|| "a".repeat(40)));
    let error = longer.unwrap_err();
    assert_eq!((error.at(), error.line()), (19, 3));
}

#[test]
fn readable_is_judged_by_where_the_address_stands() {
    assert!(readable("a", Role::Segment));
    assert!(readable("a", Role::Variant));
    assert!(readable("a", Role::Attribute));
    assert!(!readable("#a", Role::Variant));
    assert!(readable("#a", Role::Attribute));
    assert!(!readable("\"", Role::Attribute));
    assert!(readable("\"", Role::Segment));
}
