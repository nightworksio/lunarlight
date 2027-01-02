//! A client of one kind of answer alone, which writes the parts that answer
//! needs and none of the others', and how PHP reads each event.

use super::*;

/// The text at `path` of `language`'s client of `contract`.
fn client(contract: &Contract, language: Language, path: &str) -> String {
    let files = Client::new(language).files(contract).unwrap();
    text(&files, path).to_owned()
}

/// The contract of notes and the operation `export note`, which answers a
/// file a client holds as `held`.
fn filed(held: Held) -> Contract {
    let export = Operation::get("export note", "/notes/{id}/export").answers_file(200, held);
    notes().with(export).unwrap()
}

/// Fails unless `text` holds each of `held` and none of `left`.
fn holds(text: &str, held: &[&str], left: &[&str]) {
    for part in held {
        assert!(text.contains(part), "no {part}\n{text}");
    }
    for part in left {
        assert!(!text.contains(part), "{part}\n{text}");
    }
}

/// Fails unless the PHP client of `contract` writes each file of `held`
/// and none of `left`.
fn writes(contract: &Contract, held: &[&str], left: &[&str]) {
    let files = Client::new(Language::Php).files(contract).unwrap();
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    for path in held {
        assert!(paths.contains(path), "no {path}");
    }
    for path in left {
        assert!(!paths.contains(path), "{path}");
    }
}

#[test]
fn a_client_of_events_alone_reads_a_header_and_writes_no_file() {
    let contract = streaming();
    holds(
        &client(&contract, Language::Rust, "client.rs"),
        &[
            "pub struct Opened<S> {",
            "pub struct Events<S, E> {",
            "fn header_(",
            "fn file_name_(",
            "fn unescaped_(",
        ],
        &["pub struct Download"],
    );
    holds(
        &client(&contract, Language::TypeScript, "client.ts"),
        &["export class Opened {", "function _events<E>("],
        &["export class Download", "function _download("],
    );
    holds(
        &client(&contract, Language::Python, "client.py"),
        &[
            "class Opened(",
            "def _open(",
            "def _events(",
            "def _file_name(",
        ],
        &["class Download", "def _download("],
    );
    writes(
        &contract,
        &["Events.php", "Headers.php", "Opened.php", "Streams.php"],
        &["Download.php"],
    );
}

#[test]
fn a_client_of_a_file_in_memory_alone_writes_no_stream() {
    let contract = filed(Held::Memory);
    let streams = ["Streams", "Opened", "Events"];
    holds(
        &client(&contract, Language::Rust, "client.rs"),
        &["pub struct Download {", "fn file_name_("],
        &streams,
    );
    holds(
        &client(&contract, Language::TypeScript, "client.ts"),
        &["export class Download {", "async function _download("],
        &streams,
    );
    holds(
        &client(&contract, Language::Python, "client.py"),
        &["class Download(", "def _download(", "def _file_name("],
        &["Streams", "Opened", "Events", "def _open("],
    );
    holds(
        &client(&contract, Language::Php, "Client.php"),
        &[
            "return new Download(Headers::fileName($_headers), Headers::of($_headers, 'content-type'), $_answer);",
        ],
        &streams,
    );
    writes(
        &contract,
        &["Download.php", "Headers.php"],
        &["Events.php", "Opened.php", "Streams.php"],
    );
}

#[test]
fn a_client_of_a_streamed_file_alone_writes_no_download_and_no_events() {
    let contract = filed(Held::Stream);
    holds(
        &client(&contract, Language::Rust, "client.rs"),
        &[
            "pub trait Streams: Transport {",
            "pub struct Opened<S> {",
            "fn file_name_(",
        ],
        &["pub struct Download", "pub struct Events"],
    );
    holds(
        &client(&contract, Language::TypeScript, "client.ts"),
        &["export class Opened {", "function _fileName("],
        &["export class Download", "function _download(", "Events"],
    );
    holds(
        &client(&contract, Language::Python, "client.py"),
        &["class Opened(", "def _open(", "def _file_name("],
        &["class Download", "def _download(", "Events"],
    );
    holds(
        &client(&contract, Language::Php, "Client.php"),
        &["return new Opened($_status, $_headers, $_body);"],
        &["Events", "new Download("],
    );
    writes(
        &contract,
        &["Headers.php", "Opened.php", "Streams.php"],
        &["Download.php", "Events.php"],
    );
}

/// What the PHP method of [`streaming`]'s stream holds after its target.
const PHP_STREAM: &str = r"        if (!$this->transport instanceof Streams) {
            throw new \LogicException('the transport does not stream an answer');
        }
        [$_status, $_headers, $_body] = $this->transport->open('GET', $_target, ['accept' => 'text/event-stream'], null);
        if ($_status < 200 || $_status > 299) {
            $_answer = is_string($_body) ? $_body : '';
            throw ClientError::refused($_status, $_answer, [Refusal::NotFollowed]);
        }
        return new Events(new Opened($_status, $_headers, $_body), static function (#[\SensitiveParameter] string $_data) use ($_status) {
            $_read = Json::read('\\Contract\\Types\\Note', $_data);
            if (!($_read instanceof \Contract\Types\Note)) {
                throw new ClientError($_status, $_data, 'the event is not of its type');
            }
            return $_read;
        });
    }
";

#[test]
fn php_reads_each_event_as_its_type_or_as_one_of_a_few() {
    let php = client(&streaming(), Language::Php, "Client.php");
    assert!(php.contains(PHP_STREAM), "{php}");
    let either = Described::new(
        "Either",
        r##"{"anyOf": [{"$ref": "#/$defs/Note"}, {"$ref": "#/$defs/Pair"}], "$defs": {"Pair": {"anyOf": [{"$ref": "#/$defs/Shape"}, {"$ref": "#/$defs/Note"}]}}}"##,
    )
    .using(&Described::of::<Note>())
    .using(&Described::of::<Shape>());
    let follow = Operation::get("follow", "/events").streams_with(200, &either);
    let contract = Contract::new().with(follow).unwrap();
    let files = Client::new(Language::Php).files(&contract).unwrap();
    assert_eq!(unread(Language::Php, &files), Vec::<String>::new());
    holds(
        text(&files, "Client.php"),
        &[
            r"@return Events<\Contract\Types\Note|\Contract\Types\Shape>",
            r"$_read = Json::read('\\Contract\\Types\\Note|\\Contract\\Types\\Shape', $_data);",
            r"if (!($_read instanceof \Contract\Types\Note || $_read instanceof \Contract\Types\Shape)) {",
        ],
        &["'the answer is not of its type'"],
    );
}
