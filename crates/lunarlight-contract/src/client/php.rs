//! A client in PHP: the operations over a transport of the caller's, and
//! the reader and writer of the types' JSON, beside the types.

use lunarlight_codegen::{Casing, Language, Objects, Place, Writer};
use lunarlight_http::Keyed;
use lunarlight_schema::Model;

use super::{Answered, Call, HEADER, Piece, Source, going, keyed, literal, named, what};
use crate::carrier::Carrier;
use crate::operation::{Held, Refusal};

mod json;
mod streamed;

use json::{JSON_BODY, JSON_DOC, JSON_OPENING, OPENED};

/// `Transport.php`, after its namespace.
const TRANSPORT: &str = r"/** What sends a request to the service and receives its answer: the caller's HTTP client. */
interface Transport
{
    /**
     * Sends a request to the service, and answers its status, its body
     * and its headers, each by its name in lower case.
     *
     * The headers hold the client's credential. PHP keeps an argument out of
     * a trace by the attribute of the method that runs, so a transport writes
     * `#[\SensitiveParameter]` on these two itself, and on those of whatever
     * it hands them to.
     *
     * @param string $method The method, in upper case.
     * @param string $target The path and the query, which the transport joins to the service's address.
     * @param array<string, string> $headers
     * @param string|null $body JSON, where the request has a body.
     * @return array{int, string, array<string, string>}
     */
    public function send(string $method, string $target, #[\SensitiveParameter] array $headers, #[\SensitiveParameter] ?string $body): array;
}";

/// `ClientError.php` of a contract that names a refusal, after its
/// namespace and up to [`INVALID_READER`]: the error holds the refusal its
/// problem says.
const REFUSED_ERROR: &str = r"/**
 * An answer whose status is not a success, or whose body is not of its
 * type, with its status and its body: a problem, as RFC 9457 writes one,
 * where it is not a success, and the refusal its `code` says, where the
 * operation names it.
 */
final class ClientError extends \RuntimeException
{
    /** Its body, which nothing that prints or exports the error shows. */
    private readonly \SensitiveParameterValue $body;

    public function __construct(
        public readonly int $status,
        #[\SensitiveParameter]
        string $body,
        string $message,
        public readonly ?Refusal $refusal = null,
    ) {
        parent::__construct($message);
        $this->body = new \SensitiveParameterValue($body);
    }

    /** Its body. */
    public function body(): string
    {
        $body = $this->body->getValue();
        return is_string($body) ? $body : '';
    }

    /**
     * What `var_dump` and `print_r` show of it: its message, its status, and its
     * body by its length, as it may hold a credential.
     *
     * @return array<string, mixed>
     */
    public function __debugInfo(): array
    {
        return [
            'message' => $this->getMessage(),
            'status' => $this->status,
            'body' => strlen($this->body()),
            'refusal' => $this->refusal,
        ];
    }

    /**
     * The error of an answer that is not a success the operation names: of
     * the refusal among `$named` its problem's `code` says, where its status
     * is an error's.
     *
     * @param list<Refusal> $named
     */
    public static function refused(int $status, #[\SensitiveParameter] string $body, array $named): self
    {
        $problem = json_decode($body, true);
        $code = is_array($problem) ? ($problem['code'] ?? null) : null;
        foreach ($named as $refusal) {
            if ($status >= 400 && $refusal->value === $code) {
                return new self($status, $body, sprintf('the service refused the request: %s', $refusal->value), $refusal);
            }
        }
        return new self($status, $body, sprintf('the service answered %d', $status));
    }";

/// `ClientError.php`, after its namespace and up to [`INVALID_READER`].
const CLIENT_ERROR: &str = r"/**
 * An answer whose status is not a success, or whose body is not of its
 * type, with its status and its body: a problem, as RFC 9457 writes one,
 * where it is not a success.
 */
final class ClientError extends \RuntimeException
{
    /** Its body, which nothing that prints or exports the error shows. */
    private readonly \SensitiveParameterValue $body;

    public function __construct(
        public readonly int $status,
        #[\SensitiveParameter]
        string $body,
        string $message,
    ) {
        parent::__construct($message);
        $this->body = new \SensitiveParameterValue($body);
    }

    /** Its body. */
    public function body(): string
    {
        $body = $this->body->getValue();
        return is_string($body) ? $body : '';
    }

    /**
     * What `var_dump` and `print_r` show of it: its message, its status, and its
     * body by its length, as it may hold a credential.
     *
     * @return array<string, mixed>
     */
    public function __debugInfo(): array
    {
        return [
            'message' => $this->getMessage(),
            'status' => $this->status,
            'body' => strlen($this->body()),
        ];
    }";

/// What ends `ClientError.php`: the reader of the places a `422` names.
const INVALID_READER: &str = r"    /**
     * The places of the request's body that are off its type, where the
     * answer's body is a problem that names them in `errors` and
     * `errors_cut`, and null where it is not: each place its JSON Pointer
     * in the body and the keyword of the type's schema it does not meet
     * there, and whether the body is off at more places than are named.
     *
     * @return array{errors: list<array{pointer: string, reason: string}>, cut: bool}|null
     */
    public function invalid(): ?array
    {
        $problem = json_decode($this->body());
        if (!$problem instanceof \stdClass) {
            return null;
        }
        $errors = $problem->errors ?? null;
        $cut = $problem->errors_cut ?? null;
        if (!is_array($errors) || !is_bool($cut)) {
            return null;
        }
        $places = [];
        foreach ($errors as $place) {
            if (!$place instanceof \stdClass) {
                return null;
            }
            $pointer = $place->pointer ?? null;
            $reason = $place->reason ?? null;
            if (!is_string($pointer) || !is_string($reason)) {
                return null;
            }
            $places[] = ['pointer' => $pointer, 'reason' => $reason];
        }

        return ['errors' => $places, 'cut' => $cut];
    }
}";

/// The files of the client of `calls`, in `namespace`, whose types are
/// `classes`, each by its whole name, and are `open` where a union holds a
/// value it was not generated with.
pub(super) fn files(
    calls: &[Call<'_>],
    namespace: &str,
    classes: &[String],
    open: bool,
    model: Option<&Model>,
    carrier: Option<&Carrier>,
    refused: &[&Refusal],
) -> Vec<Source> {
    let head = || {
        let mut writer = Writer::new(Language::Php);
        writer.line("<?php");
        writer.blank();
        writer.comment(HEADER);
        writer.blank();
        writer.line("declare(strict_types=1);");
        writer.blank();
        writer.line(&format!("namespace {namespace};"));
        writer.blank();
        writer
    };
    let mut transport = head();
    transport.line(TRANSPORT);
    let mut error = head();
    error.line(if refused.is_empty() {
        CLIENT_ERROR
    } else {
        REFUSED_ERROR
    });
    error.blank();
    error.line(INVALID_READER);
    let mut json = head();
    json.doc(JSON_DOC);
    json.line(JSON_OPENING);
    json.indent().indent();
    for class in classes {
        json.line(&format!("{},", literal(Language::Php, class)));
    }
    json.dedent().dedent();
    json.line(
        &OPENED
            .iter()
            .fold(JSON_BODY.to_owned(), |body, (at, opened)| {
                body.replace(at, if open { opened } else { "" })
            }),
    );
    let mut client = head();
    opening(&mut client, carrier);
    let objects = model.map(|model| Objects::new(model, Language::Php));
    for call in calls {
        client.blank();
        operation(&mut client, call, namespace, objects.as_ref());
    }
    client.close("}");
    let mut files = vec![
        ("Client.php", client),
        ("ClientError.php", error),
        ("Json.php", json),
        ("Transport.php", transport),
    ];
    if !refused.is_empty() {
        let mut refusal = head();
        refusals(&mut refusal, refused);
        files.push(("Refusal.php", refusal));
    }
    let mut written = Vec::new();
    if keyed::any(calls) {
        written.push(("IdempotencyKey.php", keyed::PHP));
    }
    if calls.iter().any(|call| call.events().is_some()) {
        written.push(("Events.php", streamed::EVENTS));
    }
    if calls.iter().any(Call::streamed) {
        written.extend([
            ("Opened.php", streamed::OPENED),
            ("Streams.php", streamed::STREAMS),
        ]);
    }
    if calls.iter().any(|call| call.file() == Some(Held::Memory)) {
        written.push(("Download.php", streamed::DOWNLOAD));
    }
    if calls
        .iter()
        .any(|call| call.file().is_some() || call.streamed())
    {
        written.push(("Headers.php", streamed::HEADERS));
    }
    for (path, text) in written {
        let mut file = head();
        file.line(text);
        files.push((path, file));
    }
    files
        .into_iter()
        .map(|(path, writer)| Source {
            path: path.to_owned(),
            text: writer.finish(),
        })
        .collect()
}

/// Writes the client's class up to its operations: its constructor, and
/// where the contract has a credential, the client's own, which
/// `__debugInfo` shows as `[REDACTED]`, and the header it is sent in.
fn opening(client: &mut Writer, carrier: Option<&Carrier>) {
    let Some(carrier) = carrier else {
        client.doc("The service's operations, each sent through its transport.");
        client.line("final readonly class Client");
        client.open("{");
        client.open("public function __construct(");
        client.line("private Transport $transport,");
        client.dedent();
        client.open(") {");
        client.close("}");
        return;
    };
    client.doc(
        "The service's operations, each sent through its transport, and each but a public one with its credential.",
    );
    client.line("final readonly class Client");
    client.open("{");
    client.doc("Its credential, which nothing that prints or exports the client shows.");
    client.line("private ?\\SensitiveParameterValue $credential;");
    client.blank();
    client.open("public function __construct(");
    client.line("private Transport $transport,");
    client.line("#[\\SensitiveParameter]");
    client.line("?string $credential = null,");
    client.dedent();
    client.open(") {");
    client.line("$this->credential = $credential === null ? null : new \\SensitiveParameterValue($credential);");
    client.close("}");
    client.blank();
    client.line(DEBUG_INFO);
    client.blank();
    client.doc("The header of the credential, where the client holds one.\n\n@return array<string, string>");
    client.line("private function _credentialed(): array");
    client.open("{");
    client.line("$credential = $this->credential?->getValue();");
    client.line(&format!(
        "return is_string($credential) ? [{} => {}$credential] : [];",
        literal(Language::Php, carrier.header_name()),
        if carrier.is_bearer() {
            "'Bearer ' . "
        } else {
            ""
        }
    ));
    client.close("}");
}

/// The client's `__debugInfo`, which shows its credential as `[REDACTED]`.
const DEBUG_INFO: &str = r"    /**
     * What `var_dump` and `print_r` show of the client: its transport, and
     * its credential as `[REDACTED]`.
     *
     * @return array<string, mixed>
     */
    public function __debugInfo(): array
    {
        return [
            'transport' => $this->transport,
            'credential' => $this->credential === null ? null : '[REDACTED]',
        ];
    }";

/// What the method of `call` throws where the service does not answer with
/// a success it names: an error of the refusal its problem says, where the
/// operation names any, and of the status otherwise.
fn failed(call: &Call<'_>) -> String {
    let refusals = &call.operation.refusals;
    if refusals.is_empty() {
        return "throw new ClientError($_status, $_answer, sprintf('the service answered %d', $_status));".to_owned();
    }
    let named: Vec<String> = refusals
        .iter()
        .map(|refusal| format!("Refusal::{}", refusal_case(&refusal.code)))
        .collect();
    format!(
        "throw ClientError::refused($_status, $_answer, [{}]);",
        named.join(", ")
    )
}

/// The case of `Refusal` of the code `code`.
fn refusal_case(code: &str) -> String {
    named(Language::Php, code, Casing::Pascal, Place::Member)
}

/// Writes `Refusal.php`'s enum: a case for each of `refused`, of its code.
fn refusals(writer: &mut Writer, refused: &[&Refusal]) {
    writer.doc("Each problem an operation of the service names, by its code.");
    writer.line("enum Refusal: string");
    writer.open("{");
    for refusal in refused {
        writer.line(&format!(
            "case {} = {};",
            refusal_case(&refusal.code),
            literal(Language::Php, &refusal.code)
        ));
    }
    writer.close("}");
}

/// A name of the contract as a PHP variable, after its `$`.
fn variable(name: &str) -> String {
    named(Language::Php, name, Casing::Camel, Place::Variable)
}

/// Writes the doc of the method of `call` and its first line: its name,
/// its parameters and what it answers with, each type as `class` names
/// it.
fn heading(writer: &mut Writer, call: &Call<'_>, class: &impl Fn(&str) -> String) {
    let operation = call.operation;
    let single = call.single();
    let mut tags = String::new();
    for name in &call.repeated {
        tags.push_str("@param list<string> $");
        tags.push_str(&variable(name));
        tags.push('\n');
    }
    if let Some(body) = operation
        .body
        .as_ref()
        .filter(|_| operation.body_carried.is_list())
    {
        tags.push_str("@param list<");
        tags.push_str(&class(body));
        tags.push_str("> $body\n");
    }
    tags.push_str(&self::tags(call, class));
    let doc = what(operation).map_or_else(|| tags.clone(), |doc| format!("{doc}\n\n{tags}"));
    writer.doc(&doc);
    if let Some(said) = going(operation, str::to_owned) {
        let said = literal(Language::Php, &said);
        writer.line(&format!("#[\\Deprecated({said})]"));
    }
    let typed = |name: &str, required: bool| {
        let variable = variable(name);
        match (call.repeated(name), required) {
            (true, true) => format!("array ${variable}"),
            (true, false) => format!("array ${variable} = []"),
            (false, true) => format!("string ${variable}"),
            (false, false) => format!("?string ${variable} = null"),
        }
    };
    let mut parameters: Vec<String> = call
        .path
        .iter()
        .chain(&call.required)
        .map(|name| typed(name, true))
        .collect();
    if let Some(body) = &operation.body {
        parameters.push(if operation.body_carried.is_list() {
            "#[\\SensitiveParameter] array $body".to_owned()
        } else {
            format!("#[\\SensitiveParameter] {} $body", class(body))
        });
    }
    let key = variable(keyed::NAME);
    if operation.keyed == Some(Keyed::Required) {
        parameters.push(format!("IdempotencyKey ${key}"));
    }
    parameters.extend(call.optional.iter().map(|name| typed(name, false)));
    if operation.keyed == Some(Keyed::Optional) {
        parameters.push(format!("?IdempotencyKey ${key} = null"));
    }
    let answer = match single {
        _ if call.events().is_some() => "Events".to_owned(),
        _ if call.file() == Some(Held::Stream) => "Opened".to_owned(),
        _ if call.file() == Some(Held::Memory) => "Download".to_owned(),
        Some(single) if !single.listed => single
            .answer
            .as_ref()
            .map_or_else(|| "void".to_owned(), |(name, _)| class(name)),
        _ => "array".to_owned(),
    };
    let name = named(Language::Php, &operation.name, Casing::Camel, Place::Member);
    writer.line(&format!(
        "public function {name}({}): {answer}",
        parameters.join(", ")
    ));
}

/// Writes the method of `call`, whose types are in `namespace`'s `Types`, as
/// `objects` has them.
fn operation(writer: &mut Writer, call: &Call<'_>, namespace: &str, objects: Option<&Objects<'_>>) {
    let operation = call.operation;
    let class = |name: &str| class(name, namespace, objects);
    heading(writer, call, &class);
    writer.open("{");
    let mut target: Vec<String> = call
        .pieces
        .iter()
        .map(|piece| match piece {
            Piece::Text(text) => literal(Language::Php, text),
            Piece::Parameter(name) => format!("rawurlencode(${})", variable(name)),
        })
        .collect();
    if call.queried() {
        let pairs: Vec<String> = call
            .queries()
            .map(|name| format!("[{}, ${}]", literal(Language::Php, name), variable(name)))
            .collect();
        target.push(format!("Json::query([{}])", pairs.join(", ")));
    }
    writer.line(&format!("$_target = {};", target.join(" . ")));
    let accept = format!("'accept' => {}", literal(Language::Php, call.accept()));
    let (headers, body) = match &operation.body {
        Some(body) => {
            let write = if operation.body_carried.is_list() {
                "writeList"
            } else {
                "write"
            };
            writer.line(&format!(
                "$_body = Json::{write}({}, $body);",
                literal(Language::Php, &class(body))
            ));
            (
                format!("[{accept}, 'content-type' => 'application/json']"),
                "$_body",
            )
        }
        None => (format!("[{accept}]"), "null"),
    };
    let headers = if call.guarded {
        format!("{headers} + $this->_credentialed()")
    } else {
        headers
    };
    let key = variable(keyed::NAME);
    let headers = match operation.keyed {
        Some(Keyed::Required) => format!("{headers} + ['idempotency-key' => ${key}->value]"),
        Some(Keyed::Optional) => {
            format!("{headers} + (${key} === null ? [] : ['idempotency-key' => ${key}->value])")
        }
        None => headers,
    };
    let method = literal(Language::Php, operation.method.as_str());
    let sent = streamed::Sent {
        method: &method,
        headers: &headers,
        body,
    };
    if streamed::written(writer, call, &sent, &class) {
        return;
    }
    // The answers of several statuses are told apart below, one it declines
    // a request with among them, and only a problem is an error for sure.
    let (answered, wrong) = if call.declines() {
        (
            "[$_status, $_answer, $_headers]",
            "if (Json::problem($_headers)) {",
        )
    } else {
        (
            "[$_status, $_answer]",
            "if ($_status < 200 || $_status > 299) {",
        )
    };
    writer.line(&format!(
        "{answered} = $this->transport->send({method}, $_target, {headers}, {body});"
    ));
    writer.open(wrong);
    writer.line(&failed(call));
    writer.close("}");
    returned(writer, call, &class);
    writer.close("}");
}

/// The classes a body or an answer of the type `name` is of, among
/// `namespace`'s `Types` as `objects` has them: an object or one of a few,
/// each a class, parted by `|`.
fn class(name: &str, namespace: &str, objects: Option<&Objects<'_>>) -> String {
    let named = objects.and_then(|objects| objects.named(name));
    let classes = named.unwrap_or_else(|| vec![name.to_owned()]).into_iter();
    let classes = classes.map(|name| format!("\\{namespace}\\Types\\{name}"));
    classes.collect::<Vec<String>>().join("|")
}

/// The tags of the doc of `call`'s method: what it returns where it
/// answers with a list or has several successes, as phpstan reads it, and
/// what it throws.
fn tags(call: &Call<'_>, class: &impl Fn(&str) -> String) -> String {
    let throws = "@throws ClientError";
    if let Some((name, _)) = call.events() {
        return format!("@return Events<{}>\n{throws}", class(name));
    }
    let body = |answered: &Answered<'_>| {
        let (name, _) = answered.answer.as_ref()?;
        Some(if answered.listed {
            format!("list<{}>", class(name))
        } else {
            class(name)
        })
    };
    if let Some(single) = call.single() {
        return match body(single).filter(|_| single.listed) {
            Some(list) => format!("@return {list}\n{throws}"),
            None => throws.to_owned(),
        };
    }
    let each: Vec<String> = call
        .answers
        .iter()
        .map(|answered| {
            let body = body(answered).unwrap_or_else(|| "null".to_owned());
            format!("array{{status: {}, body: {body}}}", answered.status)
        })
        .collect();
    format!("@return {}\n{throws}", each.join("|"))
}

/// Writes what the method of `call` returns, from `$_status` and
/// `$_answer`, each class of a body as `class` names them.
fn returned(writer: &mut Writer, call: &Call<'_>, class: &impl Fn(&str) -> String) {
    let read = |writer: &mut Writer, name: &str, listed: bool| {
        let class = class(name);
        let (function, item) = if listed {
            ("readList", "$_each")
        } else {
            ("read", "$_read")
        };
        writer.line(&format!(
            "$_read = Json::{function}({}, $_answer);",
            literal(Language::Php, &class)
        ));
        let each = class
            .split('|')
            .map(|class| format!("{item} instanceof {class}"));
        let read = each.collect::<Vec<String>>().join(" || ");
        // A list is checked as one value is: each item by its class.
        writer.open(&if listed {
            format!(
                "if ($_read === null || !array_all($_read, static fn (object $_each): bool => {read})) {{"
            )
        } else {
            format!("if (!({read})) {{")
        });
        writer.line("throw new ClientError($_status, $_answer, 'the answer is not of its type');");
        writer.close("}");
    };
    if let Some(single) = call.single() {
        if let Some((name, _)) = &single.answer {
            read(writer, name, single.listed);
            writer.line("return $_read;");
        }
        return;
    }
    for answered in &call.answers {
        let status = answered.status;
        writer.open(&format!("if ($_status === {status}) {{"));
        let body = match &answered.answer {
            Some((name, _)) => {
                read(writer, name, answered.listed);
                "$_read"
            }
            None => "null",
        };
        writer.line(&format!("return ['status' => {status}, 'body' => {body}];"));
        writer.close("}");
    }
    writer.line(&failed(call));
}
