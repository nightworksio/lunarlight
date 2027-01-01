use lunarlight_lines::Measure;

use super::*;

const VENDORS: [Vendor; 9] = [
    Vendor::Slack,
    Vendor::Discord,
    Vendor::Teams,
    Vendor::Matrix,
    Vendor::Mastodon,
    Vendor::Ntfy,
    Vendor::Gotify,
    Vendor::Apprise,
    Vendor::Webhook,
];

#[test]
fn each_vendor_is_named_as_a_vector_and_its_own_pages_name_it() {
    let named: Vec<(&str, String)> = VENDORS
        .iter()
        .map(|vendor| (vendor.name(), vendor.to_string()))
        .collect();
    assert_eq!(
        named,
        [
            ("slack", "Slack".to_owned()),
            ("discord", "Discord".to_owned()),
            ("teams", "Microsoft Teams".to_owned()),
            ("matrix", "Matrix".to_owned()),
            ("mastodon", "Mastodon".to_owned()),
            ("ntfy", "ntfy".to_owned()),
            ("gotify", "Gotify".to_owned()),
            ("apprise", "Apprise".to_owned()),
            ("webhook", "a webhook".to_owned()),
        ]
    );
}

#[test]
fn each_vendor_counts_as_its_limits_are_written() {
    let measures: Vec<Measure> = VENDORS.iter().map(|vendor| vendor.measure()).collect();
    assert_eq!(
        measures,
        [
            Measure::Chars,
            Measure::Chars,
            Measure::Bytes,
            Measure::Bytes,
            Measure::Graphemes,
            Measure::Bytes,
            Measure::Bytes,
            Measure::Bytes,
            Measure::Bytes,
        ]
    );
}

#[test]
fn each_vendor_s_own_limits_are_those_its_pages_give() {
    let limits: Vec<_> = VENDORS
        .iter()
        .map(|vendor| {
            (
                vendor.title(),
                vendor.first(),
                vendor.rest(),
                vendor.message(),
            )
        })
        .collect();
    assert_eq!(
        limits,
        [
            (150, Some(3_000), Some(3_000), None),
            (256, Some(4_096), Some(2_000), None),
            (1_000, None, None, Some(28_000)),
            (256, None, None, Some(57_344)),
            (100, None, None, Some(500)),
            (256, None, None, Some(4_096)),
            (256, None, None, None),
            (256, None, None, None),
            (256, None, None, None),
        ]
    );
    assert_eq!(MOST_MATRIX_CONTENT_BYTES + 8_192, 65_536);
}

#[test]
fn each_vendor_writes_markdown_in_its_own_markup() {
    let markdown =
        "# Notes\n\n**Bold** and [a link](https://example.org/a_b) for @everyone\n\n- one";
    let written: Vec<(String, Option<String>)> = VENDORS
        .iter()
        .map(|vendor| {
            let message = vendor.profile().convert(markdown).unwrap();
            (
                message.body().to_owned(),
                message.html().map(ToOwned::to_owned),
            )
        })
        .collect();
    assert_eq!(
        written[0].0,
        "*Notes*\n\n*Bold* and <https://example.org/a_b|a link> for @everyone\n\n\u{2022} one"
    );
    assert_eq!(
        written[1].0,
        "# Notes\n\n**Bold** and a link (<https://example.org/a_b>) for @\u{200B}everyone\n\n- one"
    );
    assert_eq!(
        written[2].0,
        "**Notes**\n\n**Bold** and a link ([https://example.org/a_b](https://example.org/a_b)) for @\u{200B}everyone\n\n- one"
    );
    assert_eq!(
        written[3].0,
        "Notes\n\nBold and a link (https://example.org/a_b) for @\u{200B}everyone\n\n- one"
    );
    assert!(
        written[3]
            .1
            .as_deref()
            .is_some_and(|html| html.contains("<strong>Bold</strong>"))
    );
    assert_eq!(written[4].0, written[3].0);
    assert_eq!(written[4].1, None);
    assert_eq!(written[5], written[4]);
    assert_eq!(written[6], written[1]);
    assert_eq!(written[7], written[6]);
    assert_eq!(written[8], written[5]);
}

#[test]
fn a_link_to_matrix_to_is_no_link_on_matrix_alone() {
    for address in ["https://matrix.to/", "http://matrix.to/"] {
        let markdown = format!("[Ann]({address}#/@ann:example.org)");
        let matrix = Vendor::Matrix.profile().convert(&markdown).unwrap();
        assert_eq!(matrix.body(), "Ann", "{address}");
        assert_eq!(matrix.html(), Some("<p>Ann</p>"), "{address}");
        let mastodon = Vendor::Mastodon.profile().convert(&markdown).unwrap();
        assert!(mastodon.body().contains(address), "{address}");
    }
}
