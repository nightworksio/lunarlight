use super::*;

const OBJECT: &str = r#"{ "type": "object" }"#;

fn server() -> Server {
    Server::new(Info::new("acme", "1.0.0"), Limits::new())
}

fn refused(built: Result<Server, Error>) -> (&'static str, Option<&'static str>) {
    let error = built.err().unwrap();
    (error.kind(), error.detail())
}

#[test]
fn a_server_keeps_who_it_is_and_what_it_was_given_in_order() {
    let built = server()
        .instructions("Ask for the weather.")
        .tool(
            Tool::new("weather", "{\n  \"type\": \"object\"\n}")
                .title("Weather")
                .description("The weather of a place.")
                .output(OBJECT),
        )
        .unwrap()
        .tool(Tool::new("time", OBJECT))
        .unwrap()
        .resource(
            Resource::new("file:///a.txt", "a")
                .title("A")
                .description("The first.")
                .mime("text/plain"),
        )
        .unwrap()
        .template(
            Template::new("file:///{path}", "files")
                .title("Files")
                .description("Any file.")
                .mime("text/plain"),
        )
        .unwrap()
        .prompt(
            Prompt::new("review")
                .title("Review")
                .description("Reviews code.")
                .argument(Argument::new("code").description("The code.").required())
                .argument(Argument::new("style")),
        )
        .unwrap();
    assert_eq!(built.info(), &Info::new("acme", "1.0.0"));
    assert_eq!(built.info().name(), "acme");
    assert_eq!(built.info().version(), "1.0.0");
    assert_eq!(built.info().shown(), None);
    assert_eq!(Info::new("a", "1").title("A").shown(), Some("A"));
    assert_eq!(built.told(), Some("Ask for the weather."));
    assert_eq!(server().told(), None);
    assert_eq!(built.limits(), Limits::new());
    assert!(!built.changes());
    assert!(server().changing().changes());

    let names: Vec<&str> = built
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(names, ["weather", "time"]);
    let weather = built.tools().first().unwrap();
    assert_eq!(weather.title.as_deref(), Some("Weather"));
    assert_eq!(
        weather.description.as_deref(),
        Some("The weather of a place.")
    );
    assert_eq!(weather.input_text, r#"{"type":"object"}"#);
    let (output, _) = weather.output.as_ref().unwrap();
    assert_eq!(output, r#"{"type":"object"}"#);
    assert!(weather.input.check("{}").unwrap().is_none());
    assert!(weather.input.check("[]").unwrap().is_some());
    assert!(built.tools().get(1).unwrap().output.is_none());

    let resource = Resource {
        uri: "file:///a.txt".to_owned(),
        name: "a".to_owned(),
        title: Some("A".to_owned()),
        description: Some("The first.".to_owned()),
        mime: Some("text/plain".to_owned()),
    };
    assert_eq!(built.resources(), [resource]);
    let template = built.templates().first().unwrap();
    assert_eq!(template.uri, "file:///{path}");
    assert_eq!(template.name, "files");
    assert_eq!(template.title.as_deref(), Some("Files"));
    assert_eq!(template.description.as_deref(), Some("Any file."));
    assert_eq!(template.mime.as_deref(), Some("text/plain"));

    let prompt = built.prompts().first().unwrap();
    assert_eq!(prompt.name, "review");
    assert_eq!(prompt.title.as_deref(), Some("Review"));
    assert_eq!(prompt.description.as_deref(), Some("Reviews code."));
    let code = Argument {
        name: "code".to_owned(),
        description: Some("The code.".to_owned()),
        required: true,
    };
    assert_eq!(prompt.arguments, [code, Argument::new("style")]);
    assert!(!Argument::new("style").required);
}

#[test]
fn a_name_is_not_empty_within_its_bound_and_without_a_control_character() {
    assert!(named("a", 1).is_ok());
    assert!(named("ab", 2).is_ok());
    for (text, most) in [("", 8), ("abc", 2), ("a\nb", 8), ("a\u{7f}", 8), ("\0", 8)] {
        assert_eq!(
            named(text, most).err().map(|error| error.kind()),
            Some("bad_name")
        );
    }
    let small = Limits::new().name(4).uri(8);
    let within = |limits| Server::new(Info::new("acme", "1"), limits);
    assert!(within(small).tool(Tool::new("abcd", OBJECT)).is_ok());
    assert_eq!(
        refused(within(small).tool(Tool::new("abcde", OBJECT))),
        ("bad_name", None)
    );
    assert!(
        within(small)
            .resource(Resource::new("file:///", "abcd"))
            .is_ok()
    );
    assert_eq!(
        refused(within(small).resource(Resource::new("file:///a", "a"))),
        ("bad_name", None)
    );
    assert_eq!(
        refused(within(small).resource(Resource::new("file:///", "abcde"))),
        ("bad_name", None)
    );
    assert_eq!(
        refused(within(small).template(Template::new("file:///{a}", "a"))),
        ("bad_name", None)
    );
    assert!(within(small).prompt(Prompt::new("abcd")).is_ok());
    assert_eq!(
        refused(within(small).prompt(Prompt::new("abcde"))),
        ("bad_name", None)
    );
    assert_eq!(
        refused(within(small).prompt(Prompt::new("a").argument(Argument::new("abcde")))),
        ("bad_name", None)
    );
    assert_eq!(
        refused(server().prompt(Prompt::new(""))),
        ("bad_name", None)
    );
}

#[test]
fn a_name_is_given_once_among_its_kind() {
    let tools = server().tool(Tool::new("a", OBJECT)).unwrap();
    assert_eq!(
        refused(tools.tool(Tool::new("a", OBJECT))),
        ("duplicate", None)
    );
    let resources = server().resource(Resource::new("file:///a", "a")).unwrap();
    // Two resources may share a name, and a template a resource's URI.
    let resources = resources
        .resource(Resource::new("file:///b", "a"))
        .unwrap()
        .template(Template::new("file:///a", "a"))
        .unwrap();
    assert_eq!(
        refused(resources.resource(Resource::new("file:///a", "c"))),
        ("duplicate", None)
    );
    let templates = server()
        .template(Template::new("file:///{a}", "a"))
        .unwrap();
    assert_eq!(
        refused(templates.template(Template::new("file:///{a}", "b"))),
        ("duplicate", None)
    );
    let prompts = server().prompt(Prompt::new("a")).unwrap();
    assert_eq!(
        refused(prompts.prompt(Prompt::new("a"))),
        ("duplicate", None)
    );
    let twice = Prompt::new("b")
        .argument(Argument::new("x"))
        .argument(Argument::new("y"))
        .argument(Argument::new("x"));
    assert_eq!(refused(server().prompt(twice)), ("duplicate", None));
    // A tool, a prompt and a resource may share one name.
    let shared = server()
        .tool(Tool::new("a", OBJECT))
        .unwrap()
        .prompt(Prompt::new("a"))
        .unwrap()
        .resource(Resource::new("a", "a"));
    assert!(shared.is_ok());
}

#[test]
fn each_kind_is_counted_apart_up_to_the_entries() {
    let two = || Server::new(Info::new("acme", "1"), Limits::new().entries(2));
    let tools = two()
        .tool(Tool::new("a", OBJECT))
        .unwrap()
        .tool(Tool::new("b", OBJECT))
        .unwrap();
    assert_eq!(tools.tools().len(), 2);
    assert_eq!(
        refused(tools.tool(Tool::new("c", OBJECT))),
        ("too_many", None)
    );
    let resources = two()
        .resource(Resource::new("a", "a"))
        .unwrap()
        .resource(Resource::new("b", "b"))
        .unwrap()
        .template(Template::new("a", "a"))
        .unwrap()
        .template(Template::new("b", "b"))
        .unwrap();
    let full = resources.template(Template::new("c", "c"));
    assert_eq!(refused(full), ("too_many", None));
    let resources = two()
        .resource(Resource::new("a", "a"))
        .unwrap()
        .resource(Resource::new("b", "b"))
        .unwrap();
    assert_eq!(
        refused(resources.resource(Resource::new("c", "c"))),
        ("too_many", None)
    );
    let prompts = two()
        .prompt(Prompt::new("a"))
        .unwrap()
        .prompt(
            Prompt::new("b")
                .argument(Argument::new("x"))
                .argument(Argument::new("y")),
        )
        .unwrap();
    assert_eq!(
        refused(prompts.prompt(Prompt::new("c"))),
        ("too_many", None)
    );
    let wide = Prompt::new("a")
        .argument(Argument::new("x"))
        .argument(Argument::new("y"))
        .argument(Argument::new("z"));
    assert_eq!(refused(two().prompt(wide)), ("too_many", None));
}

#[test]
fn a_schema_is_an_object_that_schema_reads() {
    for (schema, detail) in [
        ("{", "json"),
        ("true", "invalid"),
        ("[]", "invalid"),
        (r#"{"minimun": 0}"#, "untaken"),
        (
            r#"{"$schema": "http://json-schema.org/draft-07/schema#"}"#,
            "dialect",
        ),
    ] {
        assert_eq!(
            refused(server().tool(Tool::new("a", schema))),
            ("bad_schema", Some(detail)),
            "{schema}"
        );
        assert_eq!(
            refused(server().tool(Tool::new("a", OBJECT).output(schema))),
            ("bad_schema", Some(detail)),
            "{schema}"
        );
    }
    // A schema is read within the bytes of a message.
    let small = Server::new(Info::new("acme", "1"), Limits::new().bytes(8));
    assert_eq!(
        refused(small.tool(Tool::new("a", OBJECT))),
        ("bad_schema", Some("invalid"))
    );
}
