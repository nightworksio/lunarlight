use super::*;

#[test]
fn the_limits_are_the_crate_s_own_until_set() {
    let limits = Limits::new();
    assert_eq!(limits.most_page_bytes(), 10 * 1024 * 1024);
    assert_eq!(limits.most_html_depth(), 512);
    assert_eq!(limits.most_depth(), 6);
    assert_eq!(limits.json_limits(), lunarlight_json::Limits::new());
    assert_eq!(Limits::default(), limits);
}

#[test]
fn each_bound_is_set_alone() {
    let json = lunarlight_json::Limits::new().bytes(10).depth(2);
    let limits = Limits::new()
        .page_bytes(100)
        .html_depth(3)
        .depth(0)
        .json(json);
    assert_eq!(limits.most_page_bytes(), 100);
    assert_eq!(limits.most_html_depth(), 3);
    assert_eq!(limits.most_depth(), 0);
    assert_eq!(limits.json_limits(), json);
    let other = Limits::new().depth(2);
    assert_eq!(other.most_page_bytes(), PAGE_BYTES);
    assert_eq!(other.most_html_depth(), HTML_DEPTH);
    assert_eq!(other.most_depth(), 2);
    assert_eq!(other.json_limits(), lunarlight_json::Limits::new());
    assert_eq!(Limits::new().page_bytes(1).most_depth(), DEPTH);
    assert_eq!(Limits::new().html_depth(1).most_page_bytes(), PAGE_BYTES);
}
