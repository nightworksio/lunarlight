//! The files a PHP client writes beside its client for an operation that
//! hands its answer over unread or answers with a file, each after its
//! namespace.

use lunarlight_codegen::{Language, Writer};

use super::{failed, literal};
use crate::client::Call;
use crate::operation::Held;

/// How the method of a call sends its request: its method, its headers and
/// its body, each as PHP writes it.
pub(super) struct Sent<'a> {
    pub(super) method: &'a str,
    pub(super) headers: &'a str,
    pub(super) body: &'a str,
}

/// Writes the rest of the method of `call`, sent as `sent`, where it
/// answers with a file or a stream, each class of a type as `class` names
/// them; and whether it does.
pub(super) fn written(
    writer: &mut Writer,
    call: &Call<'_>,
    sent: &Sent<'_>,
    class: &impl Fn(&str) -> String,
) -> bool {
    if call.file() == Some(Held::Memory) {
        writer.line(&format!(
            "[$_status, $_answer, $_headers] = $this->transport->send({}, $_target, {}, {});",
            sent.method, sent.headers, sent.body
        ));
        writer.open("if ($_status < 200 || $_status > 299) {");
        writer.line(&failed(call));
        writer.close("}");
        writer.line("return new Download(Headers::fileName($_headers), Headers::of($_headers, 'content-type'), $_answer);");
        writer.close("}");
        return true;
    }
    if call.streamed() {
        writer.open("if (!$this->transport instanceof Streams) {");
        writer.line("throw new \\LogicException('the transport does not stream an answer');");
        writer.close("}");
        writer.line(&format!(
            "[$_status, $_headers, $_body] = $this->transport->open({}, $_target, {}, {});",
            sent.method, sent.headers, sent.body
        ));
        writer.open("if ($_status < 200 || $_status > 299) {");
        writer.line("$_answer = is_string($_body) ? $_body : '';");
        writer.line(&failed(call));
        writer.close("}");
        let Some((name, _)) = call.events() else {
            writer.line("return new Opened($_status, $_headers, $_body);");
            writer.close("}");
            return true;
        };
        writer.open(
            "return new Events(new Opened($_status, $_headers, $_body), static function (#[\\SensitiveParameter] string $_data) use ($_status) {",
        );
        let class = class(name);
        writer.line(&format!(
            "$_read = Json::read({}, $_data);",
            literal(Language::Php, &class)
        ));
        let each: Vec<String> = class
            .split('|')
            .map(|class| format!("$_read instanceof {class}"))
            .collect();
        writer.open(&format!("if (!({})) {{", each.join(" || ")));
        writer.line("throw new ClientError($_status, $_data, 'the event is not of its type');");
        writer.close("}");
        writer.line("return $_read;");
        writer.close("});");
        writer.close("}");
        return true;
    }
    false
}

/// `Streams.php`, after its namespace.
pub(super) const STREAMS: &str = r"/** A transport that also hands over the body of an answer unread, for an operation that streams it. */
interface Streams extends Transport
{
    /**
     * Sends a request to the service, as `send` does, and answers its
     * status, its headers, each by its name in lower case, and its body:
     * unread where the status is a success, and its text read whole
     * otherwise. As with `send`, a transport writes `#[\SensitiveParameter]`
     * on the headers and the body itself.
     *
     * @param array<string, string> $headers
     * @return array{int, array<string, string>, mixed}
     */
    public function open(string $method, string $target, #[\SensitiveParameter] array $headers, #[\SensitiveParameter] ?string $body): array;
}";

/// `Opened.php`, after its namespace.
pub(super) const OPENED: &str = r"/** An answer whose body the transport hands over unread, as it streams it. */
final class Opened
{
    /** Its headers and its body, which nothing that prints or exports it shows. */
    private readonly \SensitiveParameterValue $held;

    /**
     * @param int $status Its status, a success.
     * @param array<string, string> $headers Each of its headers, by its name in lower case.
     * @param mixed $body Its body, as the transport streams it.
     */
    public function __construct(
        public readonly int $status,
        #[\SensitiveParameter]
        array $headers,
        #[\SensitiveParameter]
        mixed $body,
    ) {
        $this->held = new \SensitiveParameterValue([$headers, $body]);
    }

    /**
     * Each of its headers, by its name in lower case.
     *
     * @return array<string, string>
     */
    public function headers(): array
    {
        return $this->held()[0];
    }

    /** Its body, as the transport streams it. */
    public function body(): mixed
    {
        return $this->held()[1];
    }

    /** @return array{array<string, string>, mixed} */
    private function held(): array
    {
        /** @var array{array<string, string>, mixed} */
        return $this->held->getValue();
    }

    /**
     * What `var_dump` and `print_r` show of it: its status, and its headers by
     * name, as a header's value or the body may hold a credential.
     *
     * @return array<string, mixed>
     */
    public function __debugInfo(): array
    {
        return [
            'status' => $this->status,
            'headers' => array_keys($this->headers()),
        ];
    }

    /** Its content type, where the answer says it. */
    public function contentType(): ?string
    {
        return Headers::of($this->headers(), 'content-type');
    }

    /** The name of the file its body is, as its `content-disposition` gives it, where it does. */
    public function fileName(): ?string
    {
        return Headers::fileName($this->headers());
    }
}";

/// `Download.php`, after its namespace.
pub(super) const DOWNLOAD: &str = r"/** A file the service answered with, held in memory. */
final class Download
{
    /** Its bytes, which nothing that prints or exports it shows. */
    private readonly \SensitiveParameterValue $bytes;

    /**
     * @param string|null $name Its name, as its `content-disposition` gives it, where it does.
     * @param string|null $contentType Its content type, where the answer says it.
     * @param string $bytes Its bytes.
     */
    public function __construct(
        public readonly ?string $name,
        public readonly ?string $contentType,
        #[\SensitiveParameter]
        string $bytes,
    ) {
        $this->bytes = new \SensitiveParameterValue($bytes);
    }

    /** Its bytes. */
    public function bytes(): string
    {
        $bytes = $this->bytes->getValue();
        return is_string($bytes) ? $bytes : '';
    }

    /**
     * What `var_dump` and `print_r` show of it: its name, its content type and
     * how many bytes it has.
     *
     * @return array<string, mixed>
     */
    public function __debugInfo(): array
    {
        return [
            'name' => $this->name,
            'contentType' => $this->contentType,
            'bytes' => strlen($this->bytes()),
        ];
    }
}";

/// `Headers.php`, after its namespace.
pub(super) const HEADERS: &str = r#"/**
 * How a client reads a header of an answer, and the name of a file.
 *
 * @internal
 */
final class Headers
{
    /**
     * The value of the header `$name` among `$headers`, where one is there.
     *
     * @param array<string, string> $headers
     */
    public static function of(#[\SensitiveParameter] array $headers, string $name): ?string
    {
        foreach ($headers as $key => $value) {
            if (strtolower((string) $key) === $name) {
                return $value;
            }
        }
        return null;
    }

    /**
     * The name of a file, as the header `content-disposition` among
     * `$headers` gives it: `filename*`, in UTF-8 and escaped as RFC 8187
     * writes it, before `filename`.
     *
     * @param array<string, string> $headers
     */
    public static function fileName(#[\SensitiveParameter] array $headers): ?string
    {
        $disposition = self::of($headers, 'content-disposition');
        if ($disposition === null) {
            return null;
        }
        $parameters = [];
        foreach (explode(';', $disposition) as $part) {
            $pair = explode('=', $part, 2);
            if (count($pair) === 2) {
                $parameters[strtolower(trim($pair[0]))] ??= trim($pair[1]);
            }
        }
        $extended = explode("''", $parameters['filename*'] ?? '', 2);
        // `rawurldecode` leaves an escape that is not `%` and two hex digits
        // as it is written, which is no name the header gives.
        $escapes = preg_match('/%(?![0-9A-Fa-f]{2})/', $extended[1] ?? '') !== 1;
        if (count($extended) === 2 && strtolower($extended[0]) === 'utf-8' && $escapes) {
            $name = rawurldecode($extended[1]);
            if (preg_match('//u', $name) === 1) {
                return $name;
            }
        }
        return isset($parameters['filename']) ? trim($parameters['filename'], '"') : null;
    }
}"#;

/// `Events.php`, after its namespace.
pub(super) const EVENTS: &str = r"/**
 * A stream of server-sent events, each one's data JSON of `E`, handed over
 * unread: how heartbeats and resuming are read is the caller's own.
 *
 * @template E
 */
final class Events
{
    /** @param \Closure(string): E $reader */
    public function __construct(
        public readonly Opened $opened,
        private readonly \Closure $reader,
    ) {
    }

    /**
     * The data of one event, read as JSON of its type.
     *
     * @return E
     * @throws ClientError where it is not JSON of its type.
     */
    public function read(#[\SensitiveParameter] string $data): mixed
    {
        return ($this->reader)($data);
    }
}";
