use super::*;

fn read(rules: &[&str]) -> Suffixes {
    let mut suffixes = Suffixes::default();
    for rule in rules {
        suffixes.add(rule);
    }
    suffixes
}

#[test]
fn a_name_is_public_whole_and_no_name_under_it_is() {
    let list = read(&["co.uk", ".CO.JP", "ac.uk.", "  gov.uk  and words after it"]);
    assert!(list.public("co.uk"));
    assert!(list.public("co.uk."));
    assert!(list.public("co.jp"));
    assert!(list.public("ac.uk"));
    assert!(list.public("gov.uk"));
    assert!(!list.public("example.co.uk"));
    assert_eq!(list.len(), 4);
}

#[test]
fn a_name_of_one_label_is_always_public() {
    let list = Suffixes::default();
    assert!(list.public("uk"));
    assert!(list.public("localhost."));
    assert!(list.public(""));
    assert!(!list.public("example.uk"));
}

#[test]
fn a_wildcard_names_every_name_of_one_label_under_it_and_an_exception_takes_one_out() {
    let list = read(&["*.ck", "!www.ck"]);
    assert!(list.public("co.ck"));
    assert!(list.public("ck"));
    assert!(!list.public("www.ck"));
    assert!(!list.public("a.www.ck"));
    assert!(!list.public("a.co.ck"));
    assert!(!list.public("ck.example"));
    assert_eq!(list.len(), 2);
}

#[test]
fn an_exception_prevails_over_a_name_the_list_also_holds() {
    let list = read(&["*.kawasaki.jp", "!city.kawasaki.jp", "city.kawasaki.jp"]);
    assert!(!list.public("city.kawasaki.jp"));
    assert!(list.public("ward.kawasaki.jp"));
    // An exception under the name asked for says nothing of it.
    assert!(!list.public("kawasaki.jp"));
}

#[test]
fn comments_blank_lines_and_empty_rules_are_no_rules() {
    let list = read(&[
        "// co.uk",
        "  // ac.uk",
        "",
        "   ",
        "!",
        "*.",
        ".",
        "\tnet.uk\r",
    ]);
    assert!(!list.public("co.uk"));
    assert!(!list.public("ac.uk"));
    assert!(list.public("net.uk"));
    assert_eq!(list.len(), 1);
}

#[test]
fn a_name_in_unicode_is_matched_by_its_a_label() {
    let list = read(&["公司.cn", "*.公司.香港", "!b\u{fc}cher.公司.香港"]);
    assert!(list.public("xn--55qx5d.cn"));
    assert!(list.public("a.xn--55qx5d.xn--j6w193g"));
    assert!(!list.public("xn--bcher-kva.xn--55qx5d.xn--j6w193g"));
    assert!(!list.public("公司.cn"));
    // A label past ASCII that is no U-label, as one in capitals is not,
    // names no host.
    let refused = read(&["B\u{fc}cher.example", "a.\u{300}x"]);
    assert_eq!(refused.len(), 0);
}

#[test]
fn the_names_under_a_name_stop_at_two_labels() {
    assert_eq!(under("a.b.c").collect::<Vec<_>>(), ["a.b.c", "b.c"]);
    assert_eq!(under("b.c").collect::<Vec<_>>(), ["b.c"]);
    assert_eq!(under("c").count(), 0);
    assert_eq!(ascii(""), None);
    assert_eq!(ascii("A.b").as_deref(), Some("a.b"));
}
