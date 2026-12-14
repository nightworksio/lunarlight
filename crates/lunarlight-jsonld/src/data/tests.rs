use crate::{Limits, Options, read};

/// A page of one block holding `json`.
fn page(json: &str) -> String {
    format!(r#"<script type="application/ld+json">{json}</script>"#)
}

/// Each node of `html` as its block, its depth, its path and its types.
fn nodes(html: &str, options: &Options) -> Vec<(usize, usize, String, Vec<String>)> {
    let page = read(html, options);
    let data = page.data();
    data.nodes()
        .iter()
        .map(|node| {
            let path = node
                .json()
                .path()
                .iter()
                .map(|step| match step {
                    lunarlight_json::Step::Key(key) => format!("/{key}"),
                    lunarlight_json::Step::Index(index) => format!("/{index}"),
                })
                .collect::<String>();
            let types = node.types().into_iter().map(str::to_owned).collect();
            (node.block(), node.depth(), path, types)
        })
        .collect()
}

fn of(
    block: usize,
    depth: usize,
    path: &str,
    types: &[&str],
) -> (usize, usize, String, Vec<String>) {
    (
        block,
        depth,
        path.to_owned(),
        types.iter().map(|&name| name.to_owned()).collect(),
    )
}

#[test]
fn arrays_and_graphs_are_flattened_and_members_are_a_step_deeper() {
    let html = page(
        r#"{"@context":"https://schema.org","@graph":[
            {"@type":"WebPage","mainEntity":{"@type":"Recipe","aggregateRating":{"@type":"AggregateRating"}}},
            [{"@type":"Organization"}]
        ]}"#,
    );
    assert_eq!(
        nodes(&html, &Options::new()),
        [
            of(0, 0, "", &[]),
            of(0, 0, "/@graph/0", &["WebPage"]),
            of(0, 1, "/@graph/0/mainEntity", &["Recipe"]),
            of(
                0,
                2,
                "/@graph/0/mainEntity/aggregateRating",
                &["AggregateRating"]
            ),
            of(0, 0, "/@graph/1/0", &["Organization"]),
        ]
    );
}

#[test]
fn a_block_s_top_array_holds_nodes_at_the_top() {
    let html =
        page(r#"[{"@type":"Product","offers":[{"@type":"Offer"}]},{"@type":"BreadcrumbList"}]"#);
    assert_eq!(
        nodes(&html, &Options::new()),
        [
            of(0, 0, "/0", &["Product"]),
            of(0, 1, "/0/offers/0", &["Offer"]),
            of(0, 0, "/1", &["BreadcrumbList"]),
        ]
    );
}

#[test]
fn a_node_past_the_depth_is_not_taken() {
    let html =
        page(r#"{"@type":"A","b":{"@type":"B","@graph":[{"@type":"C","d":{"@type":"D"}}]}}"#);
    let at = |depth| {
        nodes(&html, &Options::new().limits(Limits::new().depth(depth)))
            .into_iter()
            .map(|(_, depth, _, types)| (depth, types.concat()))
            .collect::<Vec<_>>()
    };
    let named = [(0, "A"), (1, "B"), (1, "C"), (2, "D")];
    let all = named.map(|(depth, name)| (depth, name.to_owned()));
    assert_eq!(at(0), all[..1]);
    assert_eq!(at(1), all[..3]);
    assert_eq!(at(2), all);
    assert_eq!(at(6), all);
}

#[test]
fn the_context_and_a_hidden_member_are_passed_over() {
    let html = page(
        r#"{"@context":{"@vocab":"https://schema.org/","x":{"@id":"y"}},
            "a":{"@type":"Hidden"},"a":{"@type":"Shown"}}"#,
    );
    assert_eq!(
        nodes(&html, &Options::new()),
        [of(0, 0, "", &[]), of(0, 1, "/a", &["Shown"])]
    );
}

#[test]
fn a_type_is_a_string_an_array_or_an_iri() {
    let html = page(
        r#"[{"@type":"Recipe"},{"@type":["Thing","https://schema.org/Recipe",3]},
            {"@type":"http://schema.org/Recipe"},{"@type":"https://example.com/Recipe"},
            {"@type":{"@id":"Recipe"}},{"@type":null},{"name":"none"},
            {"@type":"Product","@type":"Recipe"}]"#,
    );
    let page = read(&html, &Options::new());
    let data = page.data();
    let found: Vec<(Vec<&str>, bool, bool)> = data
        .nodes()
        .iter()
        .filter(|node| node.depth() == 0)
        .map(|node| {
            (
                node.types(),
                node.is("Recipe"),
                node.is("https://schema.org/Recipe"),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (vec!["Recipe"], true, true),
            (vec!["Thing", "Recipe"], true, true),
            (vec!["Recipe"], true, true),
            (vec!["https://example.com/Recipe"], false, false),
            (vec![], false, false),
            (vec![], false, false),
            (vec![], false, false),
            (vec!["Recipe"], true, true),
        ]
    );
    // A name is compared with its case.
    assert!(!data.nodes()[0].is("recipe"));
    // With a vocabulary of its own, an IRI of it names the type, and
    // schema.org's names none.
    let own = read(
        &html,
        &Options::new().vocabularies(["https://example.com/"]),
    );
    let own = own.data();
    let named: Vec<bool> = own
        .nodes()
        .iter()
        .filter(|node| node.depth() == 0)
        .map(|node| node.is("Recipe"))
        .collect();
    assert_eq!(named, [true, false, false, true, false, false, false, true]);
}

#[test]
fn a_block_that_is_not_json_is_skipped_and_named() {
    let html = format!(
        "{}{}{}{}",
        page(r#"{"@type":"A"}"#),
        page(r#"{"@type":"B",}"#),
        page(""),
        page(r#"[{"@type":"C"}]"#),
    );
    let page = read(&html, &Options::new());
    let data = page.data();
    let skipped: Vec<(usize, &str, usize)> = data
        .skipped()
        .map(|(block, error)| (block, error.kind(), error.at()))
        .collect();
    assert_eq!(skipped, [(1, "unexpected", 13), (2, "end", 0)]);
    let found: Vec<(usize, Vec<&str>)> = data
        .nodes()
        .iter()
        .map(|node| (node.block(), node.types()))
        .collect();
    assert_eq!(found, [(0, vec!["A"]), (3, vec!["C"])]);
    assert!(data.document(0).is_some());
    assert!(data.document(1).is_none());
    assert!(data.document(4).is_none());
    assert_eq!(data.document(3).unwrap().root().span(), 0..15);
}

#[test]
fn a_block_past_the_json_limits_is_skipped() {
    let html = page(r#"{"a":{"b":{}}}"#);
    let within = |json| Options::new().limits(Limits::new().json(json));
    let deep = read(&html, &within(lunarlight_json::Limits::new().depth(2)));
    let deep = deep.data();
    let kinds: Vec<&str> = deep.skipped().map(|(_, error)| error.kind()).collect();
    assert_eq!(kinds, ["too_deep"]);
    assert!(deep.nodes().is_empty());
    let large = read(&html, &within(lunarlight_json::Limits::new().bytes(4)));
    let kinds: Vec<&str> = large
        .data()
        .skipped()
        .map(|(_, error)| error.kind())
        .collect();
    assert_eq!(kinds, ["too_large"]);
}

#[test]
fn a_repaired_string_reads_as_its_escape_says() {
    let html = page("{\"@type\":\"Question\",\"text\":\"one\ntwo\"}");
    let page = read(&html, &Options::new());
    let data = page.data();
    let node = data.nodes()[0];
    let text = node.json().get(lunarlight_json::Step::Key("text")).unwrap();
    assert_eq!(text.as_str(), Some("one\ntwo"));
}

#[test]
fn nothing_a_node_says_is_printed() {
    let html = page(r#"{"@type":"Person","token":"s3cr3t"}"#);
    let page = read(&html, &Options::new());
    let data = page.data();
    let shown = format!("{:?} {data:?}", data.nodes()[0]);
    assert!(!shown.contains("s3cr3t"), "{shown}");
    assert!(!shown.contains("Person"), "{shown}");
    assert_eq!(
        shown,
        "Node { block: 0, depth: 0, span: 0..35 } Data { blocks: 1, skipped: [] }"
    );
}
