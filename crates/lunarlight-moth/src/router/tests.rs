use std::fmt::Write as _;

use http::Method;

use super::*;

/// A table of `routes`, each a method, a template and the name it answers
/// with.
fn table(routes: &[(Method, &str, &'static str)]) -> Router<&'static str> {
    let mut built = Router::new();
    for (method, written, name) in routes {
        built.add(method.clone(), written, *name).unwrap();
    }
    built
}

/// The name of the route `method` and `path` find, or what they find
/// instead.
fn found(router: &Router<&'static str>, method: &Method, path: &str) -> String {
    match router.find(method, path, &mut 0) {
        Found::Route(route) => route.handler.to_owned(),
        Found::Unrouted => "unrouted".to_owned(),
        Found::Unallowed(allowed) => {
            let names: Vec<&str> = allowed.iter().map(Method::as_str).collect();
            format!("unallowed: {}", names.join(" "))
        }
    }
}

/// The steps `method` and `path` take in `router`.
fn steps(router: &Router<&'static str>, method: &Method, path: &str) -> usize {
    let mut steps = 0;
    let _found = router.find(method, path, &mut steps);
    steps
}

#[test]
fn a_path_finds_the_route_whose_template_it_matches() {
    let router = table(&[
        (Method::GET, "/", "root"),
        (Method::GET, "/notes", "list"),
        (Method::GET, "/notes/", "slash"),
        (Method::GET, "/notes/{id}", "show"),
        (Method::GET, "/notes/{id}/tags/{tag}", "tag"),
    ]);
    for (path, name) in [
        ("/", "root"),
        ("/notes", "list"),
        ("/notes/", "slash"),
        ("/notes/7", "show"),
        ("/notes/7/tags/red", "tag"),
        ("/notes/7/tags", "unrouted"),
        ("/note", "unrouted"),
        ("/notes/7/", "unrouted"),
        ("//notes", "unrouted"),
    ] {
        assert_eq!(found(&router, &Method::GET, path), name, "{path}");
    }
}

#[test]
fn text_is_tried_before_a_parameter_whatever_was_added_first() {
    for routes in [
        [
            (Method::GET, "/notes/new", "new"),
            (Method::GET, "/notes/{id}", "show"),
        ],
        [
            (Method::GET, "/notes/{id}", "show"),
            (Method::GET, "/notes/new", "new"),
        ],
    ] {
        let router = table(&routes);
        assert_eq!(found(&router, &Method::GET, "/notes/new"), "new");
        assert_eq!(found(&router, &Method::GET, "/notes/old"), "show");
    }
}

#[test]
fn a_segment_with_more_text_is_tried_before_one_with_less() {
    for routes in [
        [
            (Method::GET, "/files/{name}.json", "json"),
            (Method::GET, "/files/{name}", "any"),
        ],
        [
            (Method::GET, "/files/{name}", "any"),
            (Method::GET, "/files/{name}.json", "json"),
        ],
    ] {
        let router = table(&routes);
        assert_eq!(found(&router, &Method::GET, "/files/a.json"), "json");
        assert_eq!(found(&router, &Method::GET, "/files/a.xml"), "any");
    }
}

#[test]
fn the_rest_of_a_path_is_taken_last_and_as_deep_as_it_goes() {
    for routes in [
        [
            (Method::GET, "/files/{+path}", "rest"),
            (Method::GET, "/files/{id}", "one"),
            (Method::GET, "/files/{id}/meta", "meta"),
        ],
        [
            (Method::GET, "/files/{id}/meta", "meta"),
            (Method::GET, "/files/{id}", "one"),
            (Method::GET, "/files/{+path}", "rest"),
        ],
    ] {
        let router = table(&routes);
        for (path, name) in [
            ("/files/a", "one"),
            ("/files/a/meta", "meta"),
            ("/files/a/other", "rest"),
            ("/files/a/meta/b/c/d/e/f", "rest"),
            ("/files/a/b/", "rest"),
            ("/files/", "unrouted"),
            ("/files", "unrouted"),
            ("/files//a", "unrouted"),
            ("/files/a//b", "unrouted"),
            ("/files/a/../b", "unrouted"),
            ("/files/a/b/c/%2E%2e", "unrouted"),
            ("/other/a/b/c/d", "unrouted"),
        ] {
            assert_eq!(found(&router, &Method::GET, path), name, "{path}");
        }
    }
}

#[test]
fn the_rest_of_a_path_answers_a_method_no_closer_route_does() {
    let router = table(&[
        (Method::PUT, "/files/{id}", "put"),
        (Method::GET, "/files/{+path}", "rest"),
    ]);
    assert_eq!(found(&router, &Method::GET, "/files/a"), "rest");
    assert_eq!(found(&router, &Method::PUT, "/files/a"), "put");
    assert_eq!(
        found(&router, &Method::DELETE, "/files/a"),
        "unallowed: PUT GET HEAD"
    );
    assert_eq!(
        found(&router, &Method::PUT, "/files/a/b"),
        "unallowed: GET HEAD"
    );
}

#[test]
fn the_rest_of_a_path_is_one_route_whatever_it_is_named() {
    let mut router = table(&[(Method::GET, "/files/{+path}", "rest")]);
    let added = router.add(Method::GET, "/files/{+other}", "again");
    assert_eq!(added.unwrap_err().kind(), "repeated");
    router.add(Method::PUT, "/files/{+other}", "put").unwrap();
    assert_eq!(found(&router, &Method::PUT, "/files/a/b"), "put");
    assert_eq!(router.nodes(), 3);
    // The root, the text, the rest tested and then visited, however long
    // the path is.
    let long = format!("/files{}", "/a".repeat(1000));
    assert_eq!(steps(&router, &Method::GET, &long), 4);
}

#[test]
fn of_two_segments_as_specific_the_one_added_first_is_tried_first() {
    let dashed = table(&[
        (Method::GET, "/v/{a}-{b}", "dash"),
        (Method::GET, "/v/{a}.{b}", "dot"),
    ]);
    let dotted = table(&[
        (Method::GET, "/v/{a}.{b}", "dot"),
        (Method::GET, "/v/{a}-{b}", "dash"),
    ]);
    assert_eq!(found(&dashed, &Method::GET, "/v/x-y.z"), "dash");
    assert_eq!(found(&dotted, &Method::GET, "/v/x-y.z"), "dot");
    assert_eq!(found(&dashed, &Method::GET, "/v/x.z"), "dot");
}

#[test]
fn a_child_that_leads_to_no_route_gives_way_to_the_next() {
    let router = table(&[
        (Method::GET, "/a/b/d", "fixed"),
        (Method::GET, "/a/{x}/c", "named"),
        (Method::GET, "/{y}/b/e", "first"),
    ]);
    assert_eq!(found(&router, &Method::GET, "/a/b/d"), "fixed");
    assert_eq!(found(&router, &Method::GET, "/a/b/c"), "named");
    assert_eq!(found(&router, &Method::GET, "/a/b/e"), "first");
    assert_eq!(found(&router, &Method::GET, "/a/b/f"), "unrouted");
}

#[test]
fn a_method_routed_elsewhere_on_the_path_is_found_there() {
    let router = table(&[
        (Method::GET, "/notes/new", "new"),
        (Method::DELETE, "/notes/{id}", "delete"),
    ]);
    assert_eq!(found(&router, &Method::DELETE, "/notes/new"), "delete");
    assert_eq!(found(&router, &Method::GET, "/notes/new"), "new");
    assert_eq!(
        found(&router, &Method::GET, "/notes/old"),
        "unallowed: DELETE"
    );
}

#[test]
fn a_path_routed_for_other_methods_names_each_once_and_head_beside_get() {
    let router = table(&[
        (Method::GET, "/notes/{id}", "show"),
        (Method::PUT, "/notes/{id}", "put"),
        (Method::GET, "/notes/{key}.txt", "text"),
        (Method::DELETE, "/notes/{key}.txt", "delete"),
    ]);
    assert_eq!(
        found(&router, &Method::POST, "/notes/a.txt"),
        "unallowed: GET HEAD DELETE PUT"
    );
    assert_eq!(
        found(&router, &Method::POST, "/notes/a"),
        "unallowed: GET HEAD PUT"
    );
    assert_eq!(found(&router, &Method::POST, "/elsewhere"), "unrouted");
}

#[test]
fn a_head_is_answered_by_its_own_route_or_else_by_the_get() {
    let router = table(&[
        (Method::GET, "/a", "get"),
        (Method::GET, "/b", "get"),
        (Method::HEAD, "/b", "head"),
        (Method::POST, "/c", "post"),
    ]);
    assert_eq!(found(&router, &Method::HEAD, "/a"), "get");
    assert_eq!(found(&router, &Method::HEAD, "/b"), "head");
    assert_eq!(found(&router, &Method::HEAD, "/c"), "unallowed: POST");
    assert_eq!(
        found(&router, &Method::OPTIONS, "/a"),
        "unallowed: GET HEAD"
    );
}

#[test]
fn a_head_route_is_named_once_beside_a_get() {
    let router = table(&[(Method::HEAD, "/a", "head"), (Method::GET, "/a", "get")]);
    assert_eq!(found(&router, &Method::POST, "/a"), "unallowed: HEAD GET");
}

#[test]
fn a_parameter_takes_one_character_or_more_and_no_dot_segment() {
    let router = table(&[(Method::GET, "/notes/{id}", "show")]);
    for path in [
        "/notes/",
        "/notes/.",
        "/notes/..",
        "/notes/%2e",
        "/notes/%2E%2e",
    ] {
        assert_eq!(found(&router, &Method::GET, path), "unrouted", "{path}");
    }
    assert_eq!(found(&router, &Method::GET, "/notes/%41"), "show");
}

#[test]
fn text_is_matched_as_written() {
    let router = table(&[(Method::GET, "/notes", "list")]);
    for path in ["/Notes", "/note%73", "/notes%2F", "notes", "*", ""] {
        assert_eq!(found(&router, &Method::GET, path), "unrouted", "{path}");
    }
}

#[test]
fn a_route_is_refused_for_a_template_that_is_none() {
    let mut router: Router<&str> = Router::new();
    let refused = router.add(Method::GET, "notes", "list").unwrap_err();
    assert_eq!(refused.kind(), "template");
    assert_eq!(
        refused,
        RouteError::Template {
            written: "notes".to_owned(),
            fault: TemplateError::Relative,
        }
    );
    assert_eq!(
        refused.to_string(),
        format!(
            "`notes` is not a path template: {}",
            TemplateError::Relative
        )
    );
    assert!(std::error::Error::source(&refused).is_some());
    assert_eq!(router.routes().count(), 0);
}

#[test]
fn a_method_routed_to_a_template_written_alike_is_refused_and_changes_nothing() {
    let mut router: Router<&str> = Router::new();
    router.add(Method::GET, "/notes/{id}", "show").unwrap();
    let refused = router
        .add(Method::GET, "/notes/{key}", "again")
        .unwrap_err();
    assert_eq!(refused.kind(), "repeated");
    assert_eq!(
        refused.to_string(),
        "GET is routed already to a template written as `/notes/{key}` is"
    );
    assert!(std::error::Error::source(&refused).is_none());
    router.add(Method::PUT, "/notes/{key}", "put").unwrap();
    router.add(Method::GET, "/notes/{key}.txt", "text").unwrap();
    let nodes = router.nodes();
    router.add(Method::GET, "/notes", "list").unwrap();
    router.add(Method::GET, "/notes", "again").unwrap_err();
    assert_eq!(router.nodes(), nodes);
    let added: Vec<(&str, &str)> = router
        .routes()
        .map(|route| (route.method.as_str(), route.handler))
        .collect();
    assert_eq!(
        added,
        [
            ("GET", "show"),
            ("PUT", "put"),
            ("GET", "text"),
            ("GET", "list")
        ]
    );
}

#[test]
fn a_route_refused_late_makes_no_node() {
    let mut router: Router<&str> = Router::new();
    router.add(Method::GET, "/a/{b}/c", "one").unwrap();
    let nodes = router.nodes();
    router.add(Method::GET, "/a/{x}/c", "two").unwrap_err();
    assert_eq!(router.nodes(), nodes);
    router.add(Method::GET, "/a/{x}/d", "three").unwrap();
    assert_eq!(router.nodes(), nodes.saturating_add(1));
}

#[test]
fn each_route_keeps_its_template_as_written() {
    let router = table(&[
        (Method::GET, "/notes/{id}", "show"),
        (Method::PUT, "/notes/{key}", "put"),
    ]);
    let written: Vec<&str> = router
        .routes()
        .map(|route| route.template.as_str())
        .collect();
    assert_eq!(written, ["/notes/{id}", "/notes/{key}"]);
    let Found::Route(route) = router.find(&Method::PUT, "/notes/1", &mut 0) else {
        panic!("the route is found");
    };
    assert_eq!(route.template.as_str(), "/notes/{key}");
}

#[test]
fn each_node_visited_and_each_segment_tested_is_one_step() {
    let router = table(&[(Method::GET, "/a", "a"), (Method::GET, "/{x}/b", "b")]);
    // The root, its parameter tested, the text `a`.
    assert_eq!(steps(&router, &Method::GET, "/a"), 3);
    // The root, its parameter tested, and the parameter's node, which has
    // no route: the text `c` is looked up, which is no step, and nothing
    // below the parameter is tried for a path that has ended.
    assert_eq!(steps(&router, &Method::GET, "/c"), 3);
    // The root and its parameter tested, `a`, which leads nowhere deeper,
    // then the parameter's node and its child `b`.
    assert_eq!(steps(&router, &Method::GET, "/a/b"), 5);
}

#[test]
fn a_path_deeper_than_every_route_takes_no_step() {
    let router = table(&[(Method::GET, "/{a}/{b}", "two")]);
    assert_eq!(steps(&router, &Method::GET, "/x/y/z"), 0);
    assert_eq!(found(&router, &Method::GET, "/x/y/z"), "unrouted");
    let deep = "/x".repeat(10_000);
    assert_eq!(steps(&router, &Method::GET, &deep), 0);
    let empty: Router<&str> = Router::new();
    assert_eq!(steps(&empty, &Method::GET, "/"), 0);
    assert_eq!(steps(&router, &Method::GET, "relative"), 0);
}

/// A table that a search trying each way of reading a path would read in
/// time exponential in its depth: at every level both a text and a
/// parameter match, and only the last segment tells the routes apart.
fn forked(depth: usize) -> Router<&'static str> {
    let mut router = Router::new();
    let mut fixed = String::new();
    let mut named = String::new();
    for level in 0..depth {
        fixed.push_str("/a");
        write!(named, "/{{p{level}}}").unwrap();
        router
            .add(Method::GET, &format!("{fixed}{named}/end"), "end")
            .unwrap();
        router
            .add(Method::GET, &format!("{named}{fixed}/stop"), "stop")
            .unwrap();
    }
    router
}

#[test]
fn a_search_takes_no_more_steps_than_twice_the_nodes_of_its_table() {
    for depth in [1, 4, 16, 40] {
        let router = forked(depth);
        let bound = router.nodes().saturating_mul(2);
        let path = format!("{}/nowhere", "/a".repeat(depth.saturating_mul(2)));
        let taken = steps(&router, &Method::GET, &path);
        assert!(
            taken <= bound,
            "{taken} steps over {bound} at depth {depth}"
        );
        assert_eq!(found(&router, &Method::GET, &path), "unrouted");
        let end = format!("{}/end", "/a".repeat(depth.saturating_mul(2)));
        assert_eq!(found(&router, &Method::GET, &end), "end");
        let stop = format!("{}/stop", "/a".repeat(depth.saturating_mul(2)));
        assert_eq!(found(&router, &Method::GET, &stop), "stop");
    }
}

#[test]
fn a_search_of_a_forked_table_visits_each_node_once() {
    // The root, its parameter tested, `a`, its parameter tested, `a/{p0}`,
    // which has no `nowhere`, then `{p0}` and `{p0}/a`, which has none
    // either: seven nodes and tests, each once.
    let router = forked(1);
    assert_eq!(router.nodes(), 7);
    assert_eq!(steps(&router, &Method::GET, "/a/a/nowhere"), 7);
}

#[test]
fn a_fallback_or_a_stream_that_cannot_be_added_says_why_and_has_no_error_beneath() {
    for (refused, kind, said) in [
        (
            RouteError::FallbackRepeated,
            "fallback_repeated",
            "the application has a fallback already",
        ),
        (
            RouteError::FallbackGrouped,
            "fallback_grouped",
            "a fallback is the whole application's, and was added inside a group",
        ),
        (
            RouteError::Streamed {
                written: "/news".to_owned(),
            },
            "streamed",
            "`/news` holds a connection, inside a group whose answers are given again",
        ),
    ] {
        assert_eq!(refused.kind(), kind);
        assert_eq!(refused.to_string(), said);
        assert!(std::error::Error::source(&refused).is_none());
    }
}
