use super::*;
use crate::testing::ADA;

fn link(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

/// A wording that carries a link in both of its parts.
fn both() -> Template {
    Template::new("Verify your address", "Follow {link} to verify.")
        .html("<a href=\"{link}\">Verify</a> or paste {link}")
}

#[test]
fn the_mark_is_the_one_a_sign_in_links_mail_is_worded_with() {
    assert_eq!(LINK_MARK, "{link}");
}

#[test]
fn a_link_is_written_plain_into_the_text_and_escaped_into_the_html() {
    let address = "https://notes.example/verify?next=/a&b='c'&token=<t>\"";
    let mail = both().linked(ADA, &link(address)).unwrap();
    assert_eq!(mail.subject, "Verify your address");
    assert_eq!(
        mail.text,
        "Follow https://notes.example/verify?next=/a&b='c'&token=<t>\" to verify."
    );
    let escaped =
        "https://notes.example/verify?next=/a&amp;b=&#39;c&#39;&amp;token=&lt;t&gt;&quot;";
    assert_eq!(
        mail.html,
        Some(format!(
            "<a href=\"{escaped}\">Verify</a> or paste {escaped}"
        ))
    );
    assert_eq!(mail.to.len(), 1);
    assert_eq!(mail.to[0].written(), ADA);
}

#[test]
fn a_wording_with_no_html_part_is_sent_with_none() {
    let template = Template::new("Verify", "{link}");
    let mail = template
        .linked(ADA, &link("https://notes.example/v?token=t"))
        .unwrap();
    assert_eq!(mail.html, None);
    assert_eq!(mail.text, "https://notes.example/v?token=t");
}

#[test]
fn the_subject_is_sent_as_it_is_written() {
    let template = Template::new("Your {link}", "{link}");
    let mail = template
        .linked(ADA, &link("https://notes.example/v"))
        .unwrap();
    assert_eq!(mail.subject, "Your {link}");
}

#[test]
fn a_wording_carries_a_link_where_each_of_its_parts_has_a_place_for_it() {
    let text = Template::new("s", "Follow {link}");
    let none = Template::new("s", "Nothing to follow.");
    assert!(text.links() && !text.plain());
    assert!(!none.links() && none.plain());
    assert!(both().links() && !both().plain());
    // One part with a place and one without carries a link to some
    // readers alone: it is neither.
    let text_alone = text.clone().html("<p>Follow it.</p>");
    let html_alone = none.clone().html("<a href=\"{link}\">it</a>");
    assert!(!text_alone.links() && !text_alone.plain());
    assert!(!html_alone.links() && !html_alone.plain());
    let neither = none.html("<p>Nothing.</p>");
    assert!(!neither.links() && neither.plain());
}

#[test]
fn a_link_is_refused_by_a_wording_with_a_part_that_has_no_place_for_it() {
    let address = link("https://notes.example/v?token=t");
    for template in [
        Template::new("s", "Nothing to follow."),
        Template::new("s", "Follow {link}").html("<p>Follow it.</p>"),
        Template::new("s", "Follow it.").html("<a href=\"{link}\">it</a>"),
    ] {
        let refused = template.linked(ADA, &address).unwrap_err();
        assert_eq!(refused.reason(), MailErrorKind::Unmarked);
    }
}

#[test]
fn a_wording_with_no_link_is_sent_as_it_is_written() {
    let template = Template::new("Somebody asked", "An account was asked for.")
        .html("<p>An account was asked for.</p>");
    let mail = template.mail(ADA).unwrap();
    assert_eq!(mail.subject, "Somebody asked");
    assert_eq!(mail.text, "An account was asked for.");
    assert_eq!(
        mail.html.as_deref(),
        Some("<p>An account was asked for.</p>")
    );
    let plain = Template::new("Somebody asked", "An account.")
        .mail(ADA)
        .unwrap();
    assert_eq!(plain.html, None);
    assert_eq!(plain.to[0].written(), ADA);
}

#[test]
fn a_mark_that_would_be_sent_as_itself_is_refused() {
    for template in [
        Template::new("s", "Follow {link}"),
        Template::new("s", "Follow it.").html("<a href=\"{link}\">it</a>"),
        both(),
    ] {
        let refused = template.mail(ADA).unwrap_err();
        assert_eq!(refused.reason(), MailErrorKind::Marked);
    }
}

#[test]
fn an_address_that_is_none_is_refused_by_either() {
    let linked = both().linked("ada", &link("https://notes.example/v"));
    assert_eq!(linked.unwrap_err().reason(), MailErrorKind::BadMail);
    let plain = Template::new("s", "t").mail("ada\r\nBcc: eve@example.test");
    assert_eq!(plain.unwrap_err().reason(), MailErrorKind::BadMail);
}

#[test]
fn a_name_is_written_where_its_mark_stands_and_escaped_in_the_html() {
    let template = Template::new("{name}", "{name} was made: {name}.").html("<b>{name}</b>");
    let mail = template.named(ADA, "a<b").unwrap();
    assert_eq!(mail.subject, "{name}", "a subject is sent as it is");
    assert_eq!(mail.text, "a<b was made: a<b.");
    assert_eq!(mail.html.as_deref(), Some("<b>a&lt;b</b>"));
    // What a person called something is no wording: a mark in it stands.
    let marked = Template::new("s", "{name}").named(ADA, "{link}").unwrap();
    assert_eq!(marked.text, "{link}");
    let linked = both().named(ADA, "a key").unwrap_err();
    assert_eq!(linked.reason(), MailErrorKind::Marked);
}
