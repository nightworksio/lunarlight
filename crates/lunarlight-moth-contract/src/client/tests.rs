use oxc_allocator::Allocator;
use oxc_parser::{Parser, ParserReturn};
use oxc_span::SourceType;

use super::*;
use crate::Described;
use crate::Typed;
use crate::carrier::Carrier;
use crate::testing::{Note, Shape, notes};

mod streamed;

/// The files of the client of the contract of notes in `language`.
fn written(language: Language) -> Vec<Source> {
    Client::new(language).files(&notes()).unwrap()
}

/// The text of the file at `path` among `files`.
fn text<'a>(files: &'a [Source], path: &str) -> &'a str {
    files
        .iter()
        .find(|file| file.path == path)
        .map_or_else(|| panic!("no {path}"), |file| file.text.as_str())
}

/// What `language`'s grammar says is wrong with each of `files`, by its
/// path: nothing where it reads every one.
fn unread(language: Language, files: &[Source]) -> Vec<String> {
    let mut wrong = Vec::new();
    for file in files {
        let fault = match language {
            Language::Rust => syn::parse_file(&file.text)
                .err()
                .map(|error| error.to_string()),
            Language::TypeScript => {
                let allocator = Allocator::default();
                let ParserReturn {
                    diagnostics,
                    fatal_error,
                    ..
                } = Parser::new(&allocator, &file.text, SourceType::ts()).parse();
                let wrong = diagnostics.iter().count();
                (fatal_error || wrong > 0).then(|| format!("{wrong} diagnostics"))
            }
            _ => {
                let parsed = php_rs_parser::parse(&file.text);
                (!parsed.errors.is_empty()).then(|| format!("{} errors", parsed.errors.len()))
            }
        };
        if let Some(fault) = fault {
            wrong.push(format!("{}: {fault}", file.path));
        }
    }
    wrong
}

#[test]
fn each_language_s_client_is_its_operations_beside_its_types() {
    let paths = |language| {
        written(language)
            .into_iter()
            .map(|file| file.path)
            .collect::<Vec<String>>()
    };
    assert_eq!(
        paths(Language::Rust),
        [
            "client.rs",
            "mod.rs",
            "types/mod.rs",
            "types/new_note.rs",
            "types/note.rs",
            "types/owner.rs",
            "types/shape.rs",
            "types/shape_circle.rs",
            "types/shape_square.rs",
        ]
    );
    assert!(
        paths(Language::TypeScript)
            .starts_with(&["client.ts".to_owned(), "types/index.ts".to_owned()])
    );
    assert!(paths(Language::Php).starts_with(&[
        "Client.php".to_owned(),
        "ClientError.php".to_owned(),
        "Json.php".to_owned(),
        "Transport.php".to_owned(),
        "Types/NewNote.php".to_owned(),
    ]));
    assert!(paths(Language::Python).starts_with(&[
        "__init__.py".to_owned(),
        "client.py".to_owned(),
        "types/__init__.py".to_owned(),
    ]));
}

#[test]
fn every_file_of_rust_typescript_and_php_is_read_back_by_its_grammar() {
    for language in [Language::Rust, Language::TypeScript, Language::Php] {
        let files = written(language);
        assert_eq!(
            unread(language, &files),
            Vec::<String>::new(),
            "{}",
            language.name()
        );
        let untyped = Contract::new()
            .with(Operation::delete("forget note", "/notes/{id}"))
            .unwrap();
        let files = Client::new(language).files(&untyped).unwrap();
        assert_eq!(
            unread(language, &files),
            Vec::<String>::new(),
            "{}",
            language.name()
        );
        let files = Client::new(language).files(&Contract::new()).unwrap();
        assert_eq!(
            unread(language, &files),
            Vec::<String>::new(),
            "{}",
            language.name()
        );
    }
}

#[test]
fn rust_sends_each_operation_through_the_caller_s_transport() {
    let files = written(Language::Rust);
    assert_eq!(
        text(&files, "mod.rs"),
        "// Generated from a Moth application's contract. Edit the application, not this file.\n\npub mod client;\npub mod types;\n"
    );
    let client = text(&files, "client.rs");
    assert!(client.contains(
        "    pub async fn show_note(&self, id: &str, version: Option<&str>) -> Result<super::types::Note, Error<T::Error>> {\n        let mut target_ = String::new();\n        target_.push_str(\"/notes/\");\n        target_.push_str(&encoded_(id));\n        query_(&mut target_, &[(\"version\", version.as_slice())]);\n"
    ), "{client}");
    assert!(client.contains("impl<T: Transport> Client<T> {\n    /// The note of this id.\n"));
    assert!(client.contains(
        "    pub async fn write_note(&self, draft: &str, body: &super::types::NewNote) -> Result<super::types::Note, Error<T::Error>> {"
    ));
    assert!(client.contains("query_(&mut target_, &[(\"draft\", &[draft])]);"));
    assert!(client.contains(
        "::serde::Serialize::serialize(body, FiniteBody).map_err(Error::Json)?;\n        let body_ = ::serde_json::to_vec(body).map_err(Error::Json)?;"
    ));
    assert!(client.contains("struct FiniteBody;"));
    assert!(client.contains("            method: \"POST\",\n            accept: \"application/json\",\n            target: target_,\n            body: Some(body_),\n"));
    assert!(client.contains(
        "    pub async fn forget_note(&self, id: &str) -> Result<(), Error<T::Error>> {"
    ));
    assert!(client.contains("target_.push_str(\":draw\");"));
    assert!(client.contains("        Ok(())\n    }\n"));
    assert!(client.contains("    /// The note of this id.\n    ///\n    /// # Errors\n"));
}

#[test]
fn rust_writes_no_helper_it_does_not_call() {
    let bare = Contract::new()
        .with(Operation::post("ping", "/ping"))
        .unwrap();
    let files = Client::new(Language::Rust).files(&bare).unwrap();
    let client = text(&files, "client.rs");
    assert!(!client.contains("fn encoded_"));
    assert!(!client.contains("struct FiniteBody;"));
    assert!(!client.contains("fn query_"));
    assert_eq!(
        text(&files, "types/mod.rs"),
        "// Generated from a Moth application's contract. Edit the application, not this file.\n"
    );
    let files = Client::new(Language::Rust).files(&Contract::new()).unwrap();
    assert!(!text(&files, "client.rs").contains("impl<T: Transport>"));
}

#[test]
fn rust_and_typescript_write_the_encoder_for_a_path_or_a_query_alone() {
    let encoder = |language: Language, path: &str, encoder: &str| {
        for operation in [
            Operation::get("show", "/notes/{id}"),
            Operation::get("find", "/notes").query("text", false),
        ] {
            let contract = Contract::new().with(operation).unwrap();
            let files = Client::new(language).files(&contract).unwrap();
            assert!(text(&files, path).contains(encoder), "{language:?}");
        }
    };
    encoder(Language::Rust, "client.rs", "fn encoded_(");
    encoder(Language::TypeScript, "client.ts", "function _encoded(");
}

#[test]
fn typescript_sends_each_operation_with_fetch() {
    let files = written(Language::TypeScript);
    let client = text(&files, "client.ts");
    assert!(client.contains("import type * as _types from \"./types/index.js\";"));
    assert!(client.contains(
        "  /** The note of this id. */\n  async showNote(id: string, version?: string): Promise<_types.Note> {\n    const _target = \"/notes/\" + _encoded(id) + _query([[\"version\", version]]);\n"
    ), "{client}");
    assert!(client.contains(
        "  async writeNote(draft: string, body: _types.NewNote): Promise<_types.Note> {"
    ));
    assert!(client.contains("      body: _json(body),\n"));
    assert!(client.contains("    return (await _answered(_answer, \"Note\")) as _types.Note;\n"));
    assert!(client.contains("      case \"integer\":\n        // Past this a number no longer holds each integer exactly, so the\n        // answer is not the integer it was sent as.\n        return Number.isSafeInteger(value);\n"));
    assert!(client.contains("const _TYPES: Record<string, _Shape> = {\n  \"NewNote\": {\n    \"fields\": [\n      [\n        \"text\",\n        \"string\",\n        true\n      ]\n    ]\n  },\n"), "{client}");
    assert!(client.contains("  async forgetNote(id: string): Promise<void> {"));
    assert!(client.contains("function _query("));
    let bare = Contract::new()
        .with(Operation::post("ping", "/ping"))
        .unwrap();
    let files = Client::new(Language::TypeScript).files(&bare).unwrap();
    assert!(!text(&files, "client.ts").contains("function _query("));
    assert!(!text(&files, "client.ts").contains("function _encoded("));
    assert!(!text(&files, "client.ts").contains("function _json("));
    assert!(!text(&files, "client.ts").contains("const _TYPES"));
    assert!(text(&files, "types/index.ts").ends_with("export {};\n"));
}

#[test]
fn php_sends_each_operation_through_the_caller_s_transport() {
    let files = Client::new(Language::Php)
        .namespace("Acme\\Notes")
        .files(&notes())
        .unwrap();
    let client = text(&files, "Client.php");
    assert!(client.contains("namespace Acme\\Notes;\n"));
    assert!(client.contains(
        "    public function showNote(string $id, ?string $version = null): \\Acme\\Notes\\Types\\Note\n    {\n        $_target = '/notes/' . rawurlencode($id) . Json::query([['version', $version]]);\n"
    ), "{client}");
    assert!(client.contains(
        "    public function writeNote(string $draft, \\Acme\\Notes\\Types\\NewNote $body): \\Acme\\Notes\\Types\\Note"
    ));
    assert!(client.contains(r"$_body = Json::write('\\Acme\\Notes\\Types\\NewNote', $body);"));
    assert!(client.contains(r"$_read = Json::read('\\Acme\\Notes\\Types\\Note', $_answer);"));
    assert!(client.contains(r"if (!($_read instanceof \Acme\Notes\Types\Note)) {"));
    assert!(client.contains("    public function forgetNote(string $id): void\n"));
    let json = text(&files, "Json.php");
    assert!(
        json.contains(
            "    private const TYPES = [\n        'Acme\\\\Notes\\\\Types\\\\NewNote',\n"
        ),
        "{json}"
    );
    assert!(text(&files, "Types/Note.php").contains("namespace Acme\\Notes\\Types;"));
}

#[test]
fn a_php_namespace_not_written_as_php_writes_one_is_refused() {
    for namespace in ["acme", "Acme\\", "List", "Acme Notes"] {
        let error = Client::new(Language::Php)
            .namespace(namespace)
            .files(&notes())
            .unwrap_err();
        assert_eq!((error.reason(), error.at()), (Kind::Namespace, namespace));
    }
    let other = Client::new(Language::Rust)
        .namespace("acme")
        .files(&notes());
    assert!(other.is_ok());
    let files = Client::new(Language::Php).files(&notes()).unwrap();
    assert!(text(&files, "Client.php").contains("namespace Contract;\n"));
}

#[test]
fn python_sends_each_operation_through_the_caller_s_transport() {
    let files = written(Language::Python);
    assert_eq!(
        text(&files, "__init__.py"),
        "# Generated from a Moth application's contract. Edit the application, not this file.\n\nfrom .client import Client as Client\nfrom .client import ClientError as ClientError\nfrom .client import Transport as Transport\n"
    );
    let client = text(&files, "client.py");
    assert!(client.contains("ensure_ascii=False, allow_nan=False,"));
    assert!(client.contains(
        "    def show_note(self, id: str, *, version: str | None = None) -> _types.Note:\n        \"\"\"The note of this id.\"\"\"\n        return _call(self._transport, \"GET\", \"/notes/\" + _segment(id) + _query([(\"version\", version)]), None, _types.Note)\n"
    ), "{client}");
    assert!(client.contains(
        "    def write_note(self, *, draft: str, body: _types.NewNote) -> _types.Note:\n"
    ));
    assert!(client.contains(
        "    def forget_note(self, id: str) -> None:\n        _call(self._transport, \"DELETE\", \"/notes/\" + _segment(id), None, None)\n"
    ));
    assert!(client.contains(
        "    def draw(self, name: str, *, body: _types.Shape) -> None:\n        _call(self._transport, \"PUT\", \"/shapes/\" + _segment(name) + \":draw\", body, None)\n"
    ));
}

#[test]
fn a_parameter_named_as_a_method_s_receiver_is_kept_clear_of_it() {
    let contract = Contract::new()
        .with(Operation::get("show", "/users/{self}").query("this", false))
        .unwrap();
    let client = |language: Language, path: &str| {
        let files = Client::new(language).files(&contract).unwrap();
        if language != Language::Python {
            assert_eq!(unread(language, &files), Vec::<String>::new());
        }
        text(&files, path).to_owned()
    };
    assert!(
        client(Language::Python, "client.py")
            .contains("    def show(self, self_: str, *, this: str | None = None) -> None:\n")
    );
    assert!(
        client(Language::Rust, "client.rs")
            .contains("pub async fn show(&self, self_: &str, this: Option<&str>)")
    );
    assert!(
        client(Language::TypeScript, "client.ts")
            .contains("async show(self: string, this_?: string)")
    );
    assert!(
        client(Language::Php, "Client.php")
            .contains("public function show(string $self, ?string $this_ = null): void")
    );
}

#[test]
fn a_name_of_no_word_is_kept_as_it_is() {
    assert_eq!(
        named(Language::Rust, "--", Casing::Snake, Place::Variable),
        "--"
    );
    assert_eq!(
        named(Language::Rust, "type", Casing::Snake, Place::Variable),
        "r#type"
    );
}

#[test]
fn typescript_s_table_holds_each_kind_of_type() {
    let files = Client::new(Language::TypeScript)
        .files(&crate::testing::everything())
        .unwrap();
    let client = text(&files, "client.ts");
    let opening = "const _TYPES: Record<string, _Shape> = ";
    let start = client.find(opening).unwrap() + opening.len();
    let length = client[start..].find("};\n").unwrap() + 1;
    let table: String = client[start..start + length].split_whitespace().collect();
    assert_eq!(
        table,
        concat!(
            r#"{"Either":{"anyOf":["string",{"ref":"Leaf"}]},"#,
            r#""Everything":{"fields":["#,
            r#"["any","any",false],["nothing","null",false],["flag","boolean",true],"#,
            r#"["count","integer",false],["level",{"enum":[null,true,1,"high"]},false],"#,
            r#"["pair",{"tuple":[{"ref":"Names"},"number"]},false],"#,
            r#"["scores",{"map":"integer"},false],["maybe",{"nullable":"string"},false],"#,
            r#"["inner",{"shape":{"fields":[["leaf",{"ref":"Leaf"},false]]}},false]"#,
            r#"],"rest":{"ref":"Either"}},"#,
            r#""Leaf":{"fields":[["id","string",false]]},"#,
            r#""Names":{"alias":{"list":"string"}}}"#
        )
    );
    assert_eq!(unread(Language::TypeScript, &files), Vec::<String>::new());
}

/// A canvas: a closed set of strings, with and without null, a tagged union
/// and an untagged one whose options each have a key of their own.
struct Canvas;

impl Typed for Canvas {
    const NAME: &str = "Canvas";
    const SCHEMA: &str = r#"{
        "type": "object",
        "properties": {
            "tone": {"enum": ["calm", "loud"]},
            "mood": {"enum": ["glad", null]},
            "shape": {"oneOf": [
                {"type": "object", "properties": {"kind": {"const": "dot"}}, "required": ["kind"]},
                {"type": "object", "properties": {"kind": {"const": "line"}}, "required": ["kind"]}
            ]},
            "reach": {"anyOf": [
                {"enum": ["all"]},
                {"type": "object", "properties": {"only": {"type": "string"}}, "required": ["only"]}
            ]},
            "rank": {"anyOf": [{"enum": ["first"]}, {"type": "string"}]}
        }
    }"#;
}

/// The contract of a canvas.
fn canvas() -> Contract {
    let shown = Operation::get("show canvas", "/canvas").answers::<Canvas>(200);
    Contract::new().with(shown).unwrap()
}

#[test]
fn an_open_client_s_table_says_which_types_hold_more_than_they_name() {
    let table = |client: Client| {
        let files = client.files(&canvas()).unwrap();
        assert_eq!(unread(Language::TypeScript, &files), Vec::<String>::new());
        let text: String = text(&files, "client.ts").split_whitespace().collect();
        let start = text.find(r#"{"Canvas":"#).unwrap();
        let end = start + text[start..].find("};").unwrap() + 1;
        text[start..end].to_owned()
    };
    let shapes = r#""tag":"kind","variants":{"dot":{"fields":[]},"line":{"fields":[]}}"#;
    let only = r#"{"shape":{"fields":[["only","string",true]]}}"#;
    let rank = r#"["rank",{"shape":{"anyOf":[{"enum":["first"]},"string"]}},false]"#;
    assert_eq!(
        table(Client::new(Language::TypeScript)),
        [
            r#"{"Canvas":{"fields":[["tone",{"enum":["calm","loud"]},false],"#,
            r#"["mood",{"enum":["glad",null]},false],["shape",{"shape":{"#,
            shapes,
            r#"}},false],["reach",{"shape":{"anyOf":[{"enum":["all"]},"#,
            only,
            "]}},false],",
            rank,
            "]}}"
        ]
        .concat()
    );
    assert_eq!(
        table(Client::new(Language::TypeScript).open()),
        [
            r#"{"Canvas":{"fields":[["tone","string",false],"#,
            r#"["mood",{"nullable":"string"},false],["shape",{"shape":{"#,
            shapes,
            r#","open":true}},false],["reach",{"shape":{"anyOf":[{"enum":["all"]},"#,
            only,
            r#"],"known":["all","only"]}},false],"#,
            rank,
            "]}}"
        ]
        .concat()
    );
}

#[test]
fn a_client_reads_what_its_contract_does_not_name_only_where_it_is_open() {
    let readers = [
        (Language::Php, "Json.php", "function known("),
        (Language::Python, "client.py", "def _known("),
        (
            Language::TypeScript,
            "client.ts",
            "shape.known.includes(key)",
        ),
        (Language::Rust, "types/canvas_shape.rs", "Unrecognised("),
    ];
    for (language, path, reads) in readers {
        for open in [false, true] {
            let client = Client::new(language);
            let client = if open { client.open() } else { client };
            let files = client.files(&canvas()).unwrap();
            assert_eq!(text(&files, path).contains(reads), open, "{path}");
            let left = files.iter().find(|file| file.text.contains("@READ@"));
            assert!(left.is_none(), "{left:?}");
            if language != Language::Python {
                assert_eq!(unread(language, &files), Vec::<String>::new());
            }
        }
    }
}

/// A type two of whose fields are one name in every language but
/// TypeScript, which writes a field by its own.
struct Alike;

impl Typed for Alike {
    const NAME: &str = "Alike";
    const SCHEMA: &str = r#"{
        "type": "object",
        "properties": {"first-name": {"type": "string"}, "firstName": {"type": "string"}}
    }"#;
}

#[test]
fn two_names_written_alike_are_refused_and_numbered_where_asked() {
    let contract = Contract::new()
        .with(Operation::get("show person", "/person").answers::<Alike>(200))
        .unwrap();
    let refused = Client::new(Language::Rust).files(&contract).unwrap_err();
    assert_eq!(refused.reason(), Kind::Collided);
    assert_eq!(
        refused.at(),
        "in `Alike`, `first_name` names both `first-name` and `firstName`"
    );
    let numbered = Client::new(Language::Rust).numbered();
    let files = numbered.files(&contract).unwrap();
    assert!(files.iter().any(|file| file.text.contains("first_name_2")));
    assert!(Client::new(Language::TypeScript).files(&contract).is_ok());
}

#[test]
fn php_reads_and_writes_one_of_a_few_objects_as_each_class() {
    let either = Described::new(
        "Either",
        r##"{"anyOf": [{"$ref": "#/$defs/Note"}, {"$ref": "#/$defs/Pair"}], "$defs": {"Pair": {"anyOf": [{"$ref": "#/$defs/Shape"}, {"$ref": "#/$defs/Note"}]}}}"##,
    )
    .using(&Described::of::<Note>())
    .using(&Described::of::<Shape>());
    let swap = Operation::post("swap", "/swap")
        .body_with(&either)
        .answers_with(200, &either);
    let contract = Contract::new().with(swap).unwrap();
    let files = Client::new(Language::Php).files(&contract).unwrap();
    assert_eq!(unread(Language::Php, &files), Vec::<String>::new());
    let client = text(&files, "Client.php");
    let classes = r"\Contract\Types\Note|\Contract\Types\Shape";
    assert!(
        client.contains(&format!("public function swap({classes} $body): {classes}")),
        "{client}"
    );
    assert!(client.contains(&format!(
        "$_body = Json::write('{}', $body);",
        classes.replace('\\', "\\\\")
    )));
    assert!(client.contains(
        r"if (!($_read instanceof \Contract\Types\Note || $_read instanceof \Contract\Types\Shape)) {"
    ));
}

#[test]
fn each_client_names_an_object_of_one_member_after_its_union_and_that_member() {
    let setting = Described::new(
        "Setting",
        r##"{"oneOf": [
            {"$ref": "#/$defs/Note"},
            {"type": "object", "properties": {"font-size": {"type": "integer"}}, "required": ["font-size"]},
            {"type": "object", "properties": {"line-height": {"type": "number"}}, "required": ["line-height"]}
        ]}"##,
    )
    .using(&Described::of::<Note>());
    let set = Operation::put("set", "/setting")
        .body_with(&setting)
        .answers_with(200, &setting);
    let contract = Contract::new().with(set).unwrap();
    for (language, path) in [
        (Language::Php, "Types/SettingLineHeight.php"),
        (Language::Python, "types/setting_line_height.py"),
        (Language::Rust, "types/setting_line_height.rs"),
        (Language::TypeScript, "types/setting-line-height.ts"),
    ] {
        let files = Client::new(language).files(&contract).unwrap();
        let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        assert!(paths.contains(&path), "{paths:?}");
    }
    let files = Client::new(Language::Php).files(&contract).unwrap();
    assert_eq!(unread(Language::Php, &files), Vec::<String>::new());
    let client = text(&files, "Client.php");
    let classes = [
        r"\Contract\Types\Note",
        r"\Contract\Types\SettingFontSize",
        r"\Contract\Types\SettingLineHeight",
    ]
    .join("|");
    assert!(
        client.contains(&format!("public function set({classes} $body): {classes}")),
        "{client}"
    );
}

#[test]
fn a_name_made_of_a_member_that_is_taken_is_refused_or_numbered() {
    let setting = Described::new(
        "Setting",
        r#"{"oneOf": [
            {"type": "object", "properties": {"size": {"type": "integer"}}, "required": ["size"]},
            {"type": "object", "properties": {"colour": {"type": "string"}}, "required": ["colour"]}
        ], "$defs": {"SettingSize": {"type": "object", "properties": {"at": {"type": "integer"}}}}}"#,
    );
    let set = Operation::put("set", "/setting").body_with(&setting);
    let contract = Contract::new().with(set).unwrap();
    let error = Client::new(Language::Php).files(&contract).unwrap_err();
    assert_eq!(error.reason(), Kind::Collided);
    let files = Client::new(Language::Php)
        .numbered()
        .files(&contract)
        .unwrap();
    let client = text(&files, "Client.php");
    let classes = r"\Contract\Types\SettingSize2|\Contract\Types\SettingColour";
    assert!(
        client.contains(&format!("public function set({classes} $body): void")),
        "{client}"
    );
}

#[test]
fn each_client_writes_a_type_by_the_name_made_of_its_own() {
    let keys = Described::new(
        "body-device-keys",
        r#"{"type": "array", "items": {"type": "string"}}"#,
    );
    let panel = Described::new(
        "PanelArray_of_Downloader",
        r##"{"type": "object", "properties": {"keys": {"$ref": "#/$defs/body-device-keys"}}}"##,
    )
    .using(&keys);
    let setup = Described::new(
        "body-setup-answer",
        r#"{"oneOf": [
            {"type": "object", "properties": {"house": {"type": "string"}}, "required": ["house"]},
            {"type": "object", "properties": {"service-user": {"type": "string"}}, "required": ["service-user"]}
        ]}"#,
    );
    let set_up = Operation::put("set up", "/setup")
        .body_with(&setup)
        .answers_with(200, &panel);
    let contract = Contract::new().with(set_up).unwrap();
    for (language, path, signature) in [
        (
            Language::Rust,
            "client.rs",
            "body: &super::types::BodySetupAnswer",
        ),
        (
            Language::TypeScript,
            "client.ts",
            "body: _types.BodySetupAnswer): Promise<_types.PanelArray_of_Downloader>",
        ),
        (
            Language::Python,
            "client.py",
            "body: _types.BodySetupAnswer) -> _types.PanelArray_of_Downloader:",
        ),
        (
            Language::Php,
            "Client.php",
            r"setUp(\Contract\Types\BodySetupAnswerHouse|\Contract\Types\BodySetupAnswerServiceUser $body): \Contract\Types\PanelArray_of_Downloader",
        ),
    ] {
        let files = Client::new(language).files(&contract).unwrap();
        assert_eq!(unread(language, &files), Vec::<String>::new());
        let client = text(&files, path);
        assert!(client.contains(signature), "{client}");
    }
    let files = Client::new(Language::Rust).files(&contract).unwrap();
    assert!(text(&files, "client.rs").contains("super::types::PanelArray_of_Downloader"));
    let files = Client::new(Language::TypeScript).files(&contract).unwrap();
    // The table of the types holds each by the name it was given.
    assert!(
        text(&files, "client.ts").contains(r#"_answered(_answer, "PanelArray_of_Downloader")"#)
    );
}

#[test]
fn a_name_made_of_a_type_s_own_that_is_taken_is_refused_or_numbered() {
    let lowered = Described::new(
        "note",
        r#"{"type": "object", "properties": {"at": {"type": "integer"}}}"#,
    );
    let list = Operation::get("list", "/list").answers_with(200, &lowered);
    let contract = notes().with(list).unwrap();
    let error = Client::new(Language::Rust).files(&contract).unwrap_err();
    assert_eq!(error.reason(), Kind::Collided);
    let files = Client::new(Language::Rust)
        .numbered()
        .files(&contract)
        .unwrap();
    let client = text(&files, "client.rs");
    assert!(client.contains("super::types::Note2"), "{client}");
}

/// The contract of notes, with an operation that answers a note on `200`,
/// a shape on `202`, and nothing on `204`.
fn archived() -> Contract {
    let archive = Operation::post("archive note", "/notes/{id}/archive")
        .answers::<Note>(200)
        .answers::<Shape>(202)
        .answers_nothing(204);
    notes().with(archive).unwrap()
}

#[test]
fn each_client_answers_an_operation_of_several_successes_with_its_status() {
    let contract = archived();
    let client = |language| Client::new(language).files(&contract).unwrap();
    let rust = client(Language::Rust);
    let written = text(&rust, "client.rs");
    for line in [
        "pub async fn archive_note(&self, id: &str) -> Result<ArchiveNoteAnswer, Error<T::Error>> {",
        "200 => ::serde_json::from_slice(&answer_.body).map(ArchiveNoteAnswer::Ok).map_err(Error::Json),",
        "204 => Ok(ArchiveNoteAnswer::NoContent),",
        "_ => Err(Error::Status(answer_)),",
        "pub enum ArchiveNoteAnswer {",
        "Accepted(super::types::Shape),",
        "a success the operation names",
    ] {
        assert!(written.contains(line), "{line}\n{written}");
    }
    let typescript = client(Language::TypeScript);
    let written = text(&typescript, "client.ts");
    for line in [
        "async archiveNote(id: string): Promise<{ status: 200; body: _types.Note } | { status: 202; body: _types.Shape } | { status: 204 }> {",
        "switch (_answer.status) {",
        r#"return { status: 202, body: (await _answered(_answer, "Shape")) as _types.Shape };"#,
        "return { status: 204 };",
        "throw new ClientError(_answer.status, await _answer.text());",
    ] {
        assert!(written.contains(line), "{line}\n{written}");
    }
    let php = client(Language::Php);
    let written = text(&php, "Client.php");
    for line in [
        "@return array{status: 200, body: \\Contract\\Types\\Note}|array{status: 202, body: \\Contract\\Types\\Shape}|array{status: 204, body: null}",
        "public function archiveNote(string $id): array",
        "if ($_status === 202) {",
        "return ['status' => 204, 'body' => null];",
    ] {
        assert!(written.contains(line), "{line}\n{written}");
    }
    let python = client(Language::Python);
    let written = text(&python, "client.py");
    for line in [
        "def archive_note(self, id: str) -> tuple[_typing.Literal[200], _types.Note] | tuple[_typing.Literal[202], _types.Shape] | tuple[_typing.Literal[204], None]:",
        r#"return _calls(self._transport, "POST", "/notes/" + _segment(id) + "/archive", None, {200: _types.Note, 202: _types.Shape, 204: None})"#,
    ] {
        assert!(written.contains(line), "{line}\n{written}");
    }
    for (language, files) in [
        (Language::Rust, &rust),
        (Language::TypeScript, &typescript),
        (Language::Php, &php),
    ] {
        assert_eq!(
            unread(language, files),
            Vec::<String>::new(),
            "{language:?}"
        );
    }
}

#[test]
fn a_variant_of_a_status_of_no_reason_is_named_by_its_number() {
    let operation = Operation::post("keep", "/keep")
        .answers_nothing(226)
        .answers_nothing(299);
    let contract = notes().with(operation).unwrap();
    let rust = Client::new(Language::Rust).files(&contract).unwrap();
    let written = text(&rust, "client.rs");
    assert!(written.contains("    ImUsed,\n"), "{written}");
    assert!(written.contains("    Status299,\n"), "{written}");
    assert!(
        written.contains("299 => Ok(KeepAnswer::Status299),"),
        "{written}"
    );
}

#[test]
fn a_client_of_operations_of_several_successes_and_no_body_writes_no_table() {
    let operation = Operation::post("keep", "/keep")
        .body::<Note>()
        .answers_nothing(200)
        .answers_nothing(202);
    let contract = Contract::new().with(operation).unwrap();
    let typescript = Client::new(Language::TypeScript).files(&contract).unwrap();
    let written = text(&typescript, "client.ts");
    assert!(!written.contains("_TYPES"), "{written}");
}

#[test]
fn each_client_takes_a_repeated_query_as_a_list_of_texts() {
    let find = Operation::get("find", "/notes")
        .query_repeated("tag", true)
        .query("text", false)
        .query_repeated("not", false)
        .answers::<Note>(200);
    let contract = Contract::new().with(find).unwrap();
    let client = |language| Client::new(language).files(&contract).unwrap();
    let rust = client(Language::Rust);
    let written = text(&rust, "client.rs");
    for line in [
        "pub async fn find(&self, tag: &[&str], text: Option<&str>, not: &[&str])",
        r#"query_(&mut target_, &[("tag", tag), ("text", text.as_slice()), ("not", not)]);"#,
    ] {
        assert!(written.contains(line), "{line}\n{written}");
    }
    let typescript = client(Language::TypeScript);
    let written = text(&typescript, "client.ts");
    let line = "async find(tag: readonly string[], text?: string, not?: readonly string[]): Promise<_types.Note> {";
    assert!(written.contains(line), "{written}");
    let php = client(Language::Php);
    let written = text(&php, "Client.php");
    for line in [
        "@param list<string> $tag\n     * @param list<string> $not\n     * @throws ClientError",
        "public function find(array $tag, ?string $text = null, array $not = []): \\Contract\\Types\\Note",
    ] {
        assert!(written.contains(line), "{line}\n{written}");
    }
    let python = client(Language::Python);
    let written = text(&python, "client.py");
    let line = "def find(self, *, tag: list[str], text: str | None = None, not_: list[str] | None = None) -> _types.Note:";
    assert!(written.contains(line), "{written}");
    for (language, files) in [
        (Language::Rust, &rust),
        (Language::TypeScript, &typescript),
        (Language::Php, &php),
    ] {
        assert_eq!(
            unread(language, files),
            Vec::<String>::new(),
            "{language:?}"
        );
    }
}

/// The contract of notes, guarded by `credential`, with a public operation
/// beside the others.
fn guarded(carrier: Carrier) -> Contract {
    notes()
        .with(Operation::post("sign in", "/sessions").public())
        .and_then(|contract| contract.guarded_by(carrier))
        .unwrap()
}

#[test]
fn each_client_of_a_guarded_contract_sends_its_credential_but_on_a_public_operation() {
    for language in [Language::Rust, Language::TypeScript, Language::Php] {
        for carrier in [Carrier::header("X-Token"), Carrier::bearer()] {
            let files = Client::new(language).files(&guarded(carrier)).unwrap();
            let wrong = unread(language, &files);
            assert_eq!(wrong, Vec::<String>::new(), "{}", language.name());
        }
    }
    let rust = Client::new(Language::Rust)
        .files(&guarded(Carrier::header("X-Token")))
        .unwrap();
    let client = text(&rust, "client.rs");
    assert!(client.contains("pub credential: Option<Credential>,"));
    assert!(client.contains("(\"x-token\", self.0.clone())"));
    assert!(client.contains("f.write_str(\"Credential([REDACTED])\")"));
    assert!(client.contains("credential: self.credential.clone(),"));
    assert!(client.contains("credential: None,"));
    assert!(client.contains("self.transport.send(request_)"));
    let bearer = Client::new(Language::Rust)
        .files(&guarded(Carrier::bearer()))
        .unwrap();
    let client = text(&bearer, "client.rs");
    assert!(client.contains("(\"authorization\", format!(\"Bearer {}\", self.0))"));
}

#[test]
fn typescript_php_and_python_put_the_credential_in_the_headers_they_send() {
    let written = |language, carrier| {
        Client::new(language)
            .files(&guarded(carrier))
            .unwrap()
            .into_iter()
            .find(|file| file.path.starts_with("client.") || file.path == "Client.php")
            .map(|file| file.text)
            .unwrap()
    };
    let typescript = written(Language::TypeScript, Carrier::header("X-Token"));
    assert!(typescript.contains("readonly #credential: string | undefined;"));
    assert!(typescript.contains("return { \"x-token\": this.#credential };"));
    assert!(
        typescript.contains("headers: { accept: \"application/json\", ...this.#credentialed() },")
    );
    assert!(typescript.contains("headers: { accept: \"application/json\" },"));
    let bearer = written(Language::TypeScript, Carrier::bearer());
    assert!(bearer.contains("return { authorization: `Bearer ${this.#credential}` };"));
    let php = written(Language::Php, Carrier::header("X-Token"));
    assert!(php.contains("#[\\SensitiveParameter]"));
    assert!(php.contains("'credential' => $this->credential === null ? null : '[REDACTED]',"));
    assert!(php.contains("['x-token' => $this->credential]"));
    assert!(php.contains("['accept' => 'application/json'] + $this->_credentialed()"));
    let bearer = written(Language::Php, Carrier::bearer());
    assert!(bearer.contains("['authorization' => 'Bearer ' . $this->credential]"));
    let python = written(Language::Python, Carrier::header("X-Token"));
    assert!(python.contains(
        "def __init__(self, transport: Transport, credential: str | None = None) -> None:"
    ));
    assert!(python.contains("return {\"x-token\": self._credential}"));
    assert!(python.contains(", self._credentialed())"));
    assert!(python.contains("its transport, and each but a\n    public one with its credential."));
    let bearer = written(Language::Python, Carrier::bearer());
    assert!(bearer.contains("return {\"authorization\": f\"Bearer {self._credential}\"}"));
}

#[test]
fn a_header_of_a_name_that_starts_with_a_digit_is_quoted_in_typescript() {
    let typescript = Client::new(Language::TypeScript)
        .files(&guarded(Carrier::header("1key")))
        .unwrap();
    assert!(text(&typescript, "client.ts").contains("return { \"1key\": this.#credential };"));
    let bare = Client::new(Language::TypeScript)
        .files(&guarded(Carrier::header("key_1")))
        .unwrap();
    assert!(text(&bare, "client.ts").contains("return { key_1: this.#credential };"));
}

/// The contract of notes, two of whose operations refuse with problems the
/// client tells apart, one of several successes.
fn refusing() -> Contract {
    notes()
        .with(
            Operation::post("ship", "/ship")
                .refuses("NOTE_SHIPPED", 409)
                .refuses("not-found", 404),
        )
        .and_then(|contract| {
            contract.with(
                Operation::post("keep", "/keep")
                    .answers_nothing(200)
                    .answers_nothing(202)
                    .refuses("NOTE_SHIPPED", 409),
            )
        })
        .unwrap()
}

/// The text of the file of `language`'s client of [`refusing`] at `path`.
fn refusing_text(language: Language, path: &str) -> String {
    let files = Client::new(language).files(&refusing()).unwrap();
    text(&files, path).to_owned()
}

#[test]
fn each_client_tells_a_refusal_its_operation_names_from_any_other_error() {
    for language in [Language::Rust, Language::TypeScript, Language::Php] {
        let files = Client::new(language).files(&refusing()).unwrap();
        let wrong = unread(language, &files);
        assert_eq!(wrong, Vec::<String>::new(), "{}", language.name());
    }
    let rust = refusing_text(Language::Rust, "client.rs");
    assert!(rust.contains("    Refused(Refusal, Answer),"));
    assert!(rust.contains("Self::Refused(refusal, _) => write!(f, \"the service refused the request: {}\", refusal.code()),"));
    assert!(rust.contains("pub enum Refusal {\n    /// `not-found`.\n    NotFound,\n    /// `NOTE_SHIPPED`.\n    NoteShipped,\n}"));
    // The codes are the application's, so the one lint on what an enum's
    // variants are named is allowed on this enum, and on nothing else.
    assert!(rust.contains(
        "/// [`Error::Refused`] holds.\n// A variant is named after its code, and the codes often share a first word.\n#[allow(clippy::enum_variant_names)]\n#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\npub enum Refusal {\n"
    ));
    assert_eq!(rust.matches("#[allow(").count(), 1);
    assert!(rust.contains("Self::NotFound => \"not-found\","));
    assert!(
        rust.contains("return Err(refused_(answer_, &[Refusal::NotFound, Refusal::NoteShipped]));")
    );
    assert!(rust.contains("_ => Err(refused_(answer_, &[Refusal::NoteShipped])),"));
    assert!(rust.contains("fn refused_<E>(answer: Answer, named: &[Refusal]) -> Error<E> {"));
    assert!(rust.contains("return Err(Error::Status(answer_));"));

    let typescript = refusing_text(Language::TypeScript, "client.ts");
    assert!(typescript.contains("export type Refusal = \"not-found\" | \"NOTE_SHIPPED\";"));
    assert!(typescript.contains("readonly refusal: Refusal | undefined;"));
    assert!(
        typescript.contains("throw await _refused(_answer, [\"not-found\", \"NOTE_SHIPPED\"]);")
    );
    assert!(typescript.contains("async function _refused(answer: Response"));
    assert!(typescript.contains("throw new ClientError(_answer.status, await _answer.text());"));
    assert_eq!(typescript.matches("export class ClientError").count(), 1);

    let php = refusing_text(Language::Php, "Refusal.php");
    assert!(php.contains("enum Refusal: string\n{\n    case NotFound = 'not-found';\n    case NoteShipped = 'NOTE_SHIPPED';\n}"));
    let error = refusing_text(Language::Php, "ClientError.php");
    assert!(error.contains("public readonly ?Refusal $refusal = null,"));
    let client = refusing_text(Language::Php, "Client.php");
    assert!(client.contains(
        "throw ClientError::refused($_status, $_answer, [Refusal::NotFound, Refusal::NoteShipped]);"
    ));

    let python = refusing_text(Language::Python, "client.py");
    assert!(python.contains("class Refusal(_enum.Enum):\n    \"\"\"Each problem an operation of the service names, by its code.\"\"\"\n\n    NOT_FOUND = \"not-found\"\n    NOTE_SHIPPED = \"NOTE_SHIPPED\"\n"));
    assert!(python.contains(", refused=(Refusal.NOT_FOUND, Refusal.NOTE_SHIPPED,))"));
    let package = refusing_text(Language::Python, "__init__.py");
    assert!(package.contains("from .client import Refusal as Refusal\n"));
}

#[test]
fn a_client_of_no_refusal_writes_none_of_their_parts() {
    for (language, path) in [
        (Language::Rust, "client.rs"),
        (Language::TypeScript, "client.ts"),
        (Language::Php, "ClientError.php"),
        (Language::Python, "__init__.py"),
    ] {
        let files = written(language);
        assert!(
            !text(&files, path).contains("Refusal"),
            "{}",
            language.name()
        );
        assert!(files.iter().all(|file| file.path != "Refusal.php"));
    }
}
