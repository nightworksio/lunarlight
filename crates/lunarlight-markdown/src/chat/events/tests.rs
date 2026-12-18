use super::*;
use crate::chat::examples::plain;
use crate::chat::{Escape, Links};

fn text(text: &str) -> Event {
    Event::Text(text.to_owned())
}

fn read_one(markdown: &str, profile: &Profile) -> Vec<Event> {
    let blocks = read(markdown, profile).unwrap();
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    blocks.into_iter().flat_map(|block| block.events).collect()
}

#[test]
fn each_block_at_the_top_is_read_with_where_it_starts() {
    let blocks = read("a\n\n[r]: https://x.example\n\n> b", &plain()).unwrap();
    assert_eq!(
        blocks,
        [
            Block {
                events: vec![
                    Event::Start(Tag::Paragraph),
                    text("a"),
                    Event::End(End::Paragraph)
                ],
                at: 0,
            },
            Block {
                events: vec![
                    Event::Start(Tag::Quote),
                    Event::Start(Tag::Paragraph),
                    text("b"),
                    Event::End(End::Paragraph),
                    Event::End(End::Quote),
                ],
                at: 27,
            },
        ]
    );
}

#[test]
fn lists_carry_their_start_their_looseness_and_their_tasks() {
    assert_eq!(
        read_one("3. [x] a\n\n4. b", &plain()),
        [
            Event::Start(Tag::List {
                start: Some(3),
                loose: true
            }),
            Event::Start(Tag::Item(Some(true))),
            Event::Start(Tag::Paragraph),
            text("a"),
            Event::End(End::Paragraph),
            Event::End(End::Item),
            Event::Start(Tag::Item(None)),
            Event::Start(Tag::Paragraph),
            text("b"),
            Event::End(End::Paragraph),
            Event::End(End::Item),
            Event::End(End::List),
        ]
    );
    assert_eq!(
        read_one("- [ ] a", &plain()).first(),
        Some(&Event::Start(Tag::List {
            start: None,
            loose: false
        }))
    );
}

#[test]
fn inline_elements_and_leaves_are_read_in_order() {
    assert_eq!(
        read_one("# *a* **b** ~~c~~ `d`", &plain()),
        [
            Event::Start(Tag::Heading(1)),
            Event::Start(Tag::Emphasis),
            text("a"),
            Event::End(End::Emphasis),
            text(" "),
            Event::Start(Tag::Strong),
            text("b"),
            Event::End(End::Strong),
            text(" "),
            Event::Start(Tag::Strike),
            text("c"),
            Event::End(End::Strike),
            text(" "),
            Event::Code("d".to_owned()),
            Event::End(End::Heading),
        ]
    );
    let broken = read_one("a  \nb", &plain());
    assert!(broken.contains(&Event::Break), "{broken:?}");
    assert_eq!(read_one("***", &plain()), [Event::Rule]);
}

#[test]
fn a_code_block_holds_its_text_and_a_language_that_is_a_name() {
    assert_eq!(
        read_one("```rust x\na\n```", &plain()),
        [
            Event::Start(Tag::Code("rust".to_owned())),
            text("a"),
            Event::End(End::Code),
        ]
    );
    assert_eq!(
        read_one("    a", &plain()),
        [
            Event::Start(Tag::Code(String::new())),
            text("a"),
            Event::End(End::Code)
        ]
    );
}

#[test]
fn raw_html_is_text_in_a_paragraph_of_its_own_or_in_its_line() {
    assert_eq!(
        read_one("<div>\nx\n</div>", &plain()),
        [
            Event::Start(Tag::Paragraph),
            text("<div>\nx\n</div>"),
            Event::End(End::Paragraph),
        ]
    );
    assert_eq!(
        read_one("a <b>c</b>", &plain()),
        [
            Event::Start(Tag::Paragraph),
            text("a "),
            text("<b>"),
            text("c"),
            text("</b>"),
            Event::End(End::Paragraph),
        ]
    );
}

#[test]
fn a_link_is_kept_only_to_the_web_or_mail_and_never_within_another() {
    let link = |url: &str| Event::Start(Tag::Link(url.to_owned()));
    assert_eq!(
        read_one("[a](https://x.example/(b)) [c](javascript:d)", &plain()),
        [
            Event::Start(Tag::Paragraph),
            link("https://x.example/%28b%29"),
            text("a"),
            Event::End(End::Link),
            text(" "),
            text("c"),
            Event::End(End::Paragraph),
        ]
    );
    assert_eq!(
        read_one(
            "[a [b](https://b.example) ![i](https://i.example)](https://a.example)",
            &plain()
        ),
        [
            Event::Start(Tag::Paragraph),
            text("[a "),
            link("https://b.example"),
            text("b"),
            Event::End(End::Link),
            text(" "),
            link("https://i.example"),
            text("i"),
            Event::End(End::Link),
            text("](https://a.example)"),
            Event::End(End::Paragraph),
        ]
    );
    assert_eq!(
        read_one("[![i](https://i.example) x](https://a.example)", &plain()),
        [
            Event::Start(Tag::Paragraph),
            link("https://a.example"),
            text("i"),
            text(" x"),
            Event::End(End::Link),
            Event::End(End::Paragraph),
        ]
    );
}

#[test]
fn an_image_is_a_link_to_it_or_its_description_alone() {
    let profile = Profile::new(Escape::Neutral, Links::Spelled).mentions(&["https://m.example/"]);
    assert_eq!(
        read_one(
            "![a](https://i.example) ![](https://i.example) ![b](https://m.example/x) ![](javascript:x)",
            &profile
        ),
        [
            Event::Start(Tag::Paragraph),
            Event::Start(Tag::Link("https://i.example".to_owned())),
            text("a"),
            Event::End(End::Link),
            text(" "),
            Event::Start(Tag::Link("https://i.example".to_owned())),
            Event::End(End::Link),
            text(" "),
            text("b"),
            text(" "),
            Event::End(End::Paragraph),
        ]
    );
    assert_eq!(
        read_one("![a][i] ![b][j]\n\n[i]: https://i.example", &plain()),
        [
            Event::Start(Tag::Paragraph),
            Event::Start(Tag::Link("https://i.example".to_owned())),
            text("a"),
            Event::End(End::Link),
            text(" ![b][j]"),
            Event::End(End::Paragraph),
        ]
    );
}

#[test]
fn markdown_is_read_without_tables_or_bare_addresses() {
    assert_eq!(
        read_one("| a |\n| - |\n| b | www.x.example a@b.example", &plain()),
        [
            Event::Start(Tag::Paragraph),
            text("| a |\n| - |\n| b | www.x.example a@b.example"),
            Event::End(End::Paragraph),
        ]
    );
}
