//! A client in PHP: the operations over a transport of the caller's, and
//! the reader and writer of the types' JSON, beside the types.

use lunarlight_codegen::{Casing, Language, Place, Writer, objects};

use lunarlight_schema::Model;

use super::{Call, HEADER, Piece, Source, literal, named};
use crate::carrier::Carrier;
use crate::operation::Refusal;

mod streamed;

/// `Transport.php`, after its namespace.
const TRANSPORT: &str = r"/** What sends a request to the service and receives its answer: the caller's HTTP client. */
interface Transport
{
    /**
     * Sends a request to the service, and answers its status and its body.
     *
     * @param string $method The method, in upper case.
     * @param string $target The path and the query, which the transport joins to the service's address.
     * @param array<string, string> $headers
     * @param string|null $body JSON, where the request has a body.
     * @return array{int, string}
     */
    public function send(string $method, string $target, array $headers, ?string $body): array;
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
    public function __construct(
        public readonly int $status,
        public readonly string $body,
        string $message,
        public readonly ?Refusal $refusal = null,
    ) {
        parent::__construct($message);
    }

    /**
     * The error of an answer that is not a success the operation names: of
     * the refusal among `$named` its problem's `code` says, where its status
     * is an error's.
     *
     * @param list<Refusal> $named
     */
    public static function refused(int $status, string $body, array $named): self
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
    public function __construct(
        public readonly int $status,
        public readonly string $body,
        string $message,
    ) {
        parent::__construct($message);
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
        $problem = json_decode($this->body);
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

/// `Json.php`'s class, after its doc and up to its list of types.
const JSON_OPENING: &str = r"final class Json
{
    /** Every class, enum and interface of the types, among which an interface's classes are found. */
    private const TYPES = [";

/// `Json.php`'s class, after its list of types.
const JSON_BODY: &str = r#"    ];

    /**
     * The value `json` reads as, of `type`, a class or an interface or a
     * union of them as phpstan writes one, or null where it is none.
     */
    public static function read(string $type, string $json): ?object
    {
        $at = 0;
        try {
            $value = json_decode($json, false, 512, \JSON_THROW_ON_ERROR);
        } catch (\JsonException) {
            return null;
        }
        [$fits, $read] = self::value(self::union($type, $at, ''), $value);
        return $fits && is_object($read) ? $read : null;
    }

    /**
     * `value`, of `type`, a class or an interface or a union of them, as
     * JSON.
     *
     * @throws \JsonException
     */
    public static function write(string $type, object $value): string
    {
        $at = 0;
        $flags = \JSON_THROW_ON_ERROR | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_PRESERVE_ZERO_FRACTION;
        return json_encode(self::out(self::union($type, $at, ''), $value), $flags);
    }

    /**
     * The query of each value of `pairs` that is given, each a pair of its own.
     *
     * @param list<array{string, string|list<string>|null}> $pairs
     */
    public static function query(array $pairs): string
    {
        $given = [];
        foreach ($pairs as [$name, $value]) {
            foreach ((array) $value as $each) {
                $given[] = rawurlencode($name) . '=' . rawurlencode($each);
            }
        }
        return $given === [] ? '' : '?' . implode('&', $given);
    }

    /**
     * Whether `value` is of `type`, and what it reads as.
     *
     * @param array{string, mixed} $type
     * @return array{bool, mixed}
     */
    private static function value(array $type, mixed $value): array
    {
        [$kind, $of] = $type;
        switch ($kind) {
            case 'union':
                foreach ($of as $part) {
                    $read = self::value($part, $value);
                    if ($read[0]) {
                        return $read;
                    }
                }
                return [false, null];
            case 'literal':
                return [$value === $of, $value];
            case 'list':
            case 'tuple':
                if (!is_array($value) || ($kind === 'tuple' && count($value) !== count($of))) {
                    return [false, null];
                }
                $items = [];
                foreach ($value as $index => $item) {
                    [$fits, $read] = self::value($kind === 'list' ? $of : $of[$index], $item);
                    if (!$fits) {
                        return [false, null];
                    }
                    $items[] = $read;
                }
                return [true, $items];
            case 'map':
                if (!$value instanceof \stdClass) {
                    return [false, null];
                }
                $members = [];
                foreach (get_object_vars($value) as $name => $member) {
                    [$fits, $read] = self::value($of, $member);
                    if (!$fits) {
                        return [false, null];
                    }
                    $members[(string) $name] = $read;
                }
                return [true, $members];
            case 'class':
                return self::instance($of, $value);
            default:
                return match ($of) {
                    'int' => [is_int($value), $value],
                    'float' => [is_int($value) || is_float($value), is_int($value) ? (float) $value : $value],
                    'string' => [is_string($value), $value],
                    'bool' => [is_bool($value), $value],
                    'true' => [$value === true, $value],
                    'false' => [$value === false, $value],
                    'null' => [$value === null, null],
                    'array' => [is_array($value) || $value instanceof \stdClass, self::plain($value)],
                    default => [true, self::plain($value)],
                };
        }
    }

    /**
     * Whether `value` is of the class, enum or interface `class`, and what
     * it reads as: a class by its constructor, an enum by its value, and an
     * interface as the first class of it that it is.
     *
     * @return array{bool, mixed}
     */
    private static function instance(string $class, mixed $value): array
    {
        if (enum_exists($class)) {
            if (!is_subclass_of($class, \BackedEnum::class) || !is_string($value)) {
                return [false, null];
            }
            $case = $class::tryFrom($value);
            return [$case !== null, $case];
        }
        if (interface_exists($class)) {
            foreach (self::TYPES as $variant) {
                if (is_subclass_of($variant, $class)) {
                    $read = self::instance($variant, $value);
                    if ($read[0]) {
                        return $read;
                    }
                }
            }
            return [false, null];
        }
@READ@        if (!class_exists($class) || !$value instanceof \stdClass) {
            return [false, null];
        }
        $members = get_object_vars($value);
        $arguments = [];
        $named = [];
        $rest = null;
        foreach (self::parameters($class) as [$parameter, $json, $type]) {
            $default = $parameter->isDefaultValueAvailable() ? $parameter->getDefaultValue() : null;
            if ($default === []) {
                $rest = [$parameter->getName(), $type];
                continue;
            }
            $named[$json] = true;
            if (array_key_exists($json, $members)) {
                [$fits, $read] = self::value($type, $members[$json]);
                if (!$fits) {
                    return [false, null];
                }
                $arguments[$parameter->getName()] = $read;
            } elseif (!$default instanceof \UnitEnum) {
                // Only a field that may be left out defaults to `_Unset`; a
                // variant's tag defaults to its value, and is always there.
                return [false, null];
            }
        }
        if ($rest !== null) {
            [$fits, $read] = self::value($rest[1], (object) array_diff_key($members, $named));
            if (!$fits) {
                return [false, null];
            }
            $arguments[$rest[0]] = $read;
        }
        return [true, new $class(...$arguments)];
    }

@OTHER@    /**
     * `value`, of `type`, as `json_encode` writes it: an object as one of
     * its JSON's members, a field left out left out.
     *
     * @param array{string, mixed} $type
     */
    private static function out(array $type, mixed $value): mixed
    {
        [$kind, $of] = $type;
        if ($kind === 'union') {
            foreach ($of as $part) {
                if (self::holds($part, $value)) {
                    return self::out($part, $value);
                }
            }
            return $value;
        }
        if (($kind === 'list' || $kind === 'tuple') && is_array($value)) {
            $items = [];
            foreach (array_values($value) as $index => $item) {
                $items[] = self::out($kind === 'list' ? $of : ($of[$index] ?? ['scalar', 'mixed']), $item);
            }
            return $items;
        }
        if ($kind === 'map' && is_array($value)) {
            $members = new \stdClass();
            foreach ($value as $name => $member) {
                $members->{(string) $name} = self::out($of, $member);
            }
            return $members;
        }
        if ($value instanceof \BackedEnum) {
            return $value->value;
        }
        if (!is_object($value) || $value instanceof \UnitEnum || $value instanceof \stdClass) {
            return $value;
        }
@WRITTEN@        $members = new \stdClass();
        foreach (self::parameters($value::class) as [$parameter, $json, $parameterType]) {
            $member = $value->{$parameter->getName()};
            if ($member instanceof \UnitEnum && !$member instanceof \BackedEnum) {
                continue;
            }
            $default = $parameter->isDefaultValueAvailable() ? $parameter->getDefaultValue() : null;
            if ($default === [] && is_array($member)) {
                foreach ($member as $name => $kept) {
                    $members->{(string) $name} = self::out($parameterType[1], $kept);
                }
                continue;
            }
            $members->{$json} = self::out($parameterType, $member);
        }
        return $members;
    }

    /**
     * Whether `value` is of the part `type` of a union, by what it is at
     * its top.
     *
     * @param array{string, mixed} $type
     */
    private static function holds(array $type, mixed $value): bool
    {
        [$kind, $of] = $type;
        return match ($kind) {
            'union' => array_any($of, fn (array $part): bool => self::holds($part, $value)),
            'literal' => $value === $of,
            'list' => is_array($value) && array_is_list($value),
            'tuple' => is_array($value) && array_is_list($value) && count($value) === count($of),
            'map' => is_array($value),
            'class' => $value instanceof $of,
            default => match ($of) {
                'int' => is_int($value),
                'float' => is_float($value) || is_int($value),
                'string' => is_string($value),
                'bool' => is_bool($value),
                'true' => $value === true,
                'false' => $value === false,
                'null' => $value === null,
                'array' => is_array($value),
                default => true,
            },
        };
    }

    /** `value`, its objects as arrays of their members. */
    private static function plain(mixed $value): mixed
    {
        if ($value instanceof \stdClass) {
            $value = get_object_vars($value);
        }
        return is_array($value) ? array_map(self::plain(...), $value) : $value;
    }

    /**
     * Each parameter of the constructor of `class`, with its name in the
     * JSON and its type: as phpstan reads it in the constructor's doc, or
     * as PHP declares it.
     *
     * @return list<array{\ReflectionParameter, string, array{string, mixed}}>
     */
    private static function parameters(string $class): array
    {
        $reflected = new \ReflectionClass($class);
        $constructor = $reflected->getConstructor();
        if ($constructor === null) {
            return [];
        }
        $space = $reflected->getNamespaceName();
        $said = [];
        $doc = (string) $constructor->getDocComment();
        $at = 0;
        while (($found = strpos($doc, '@param', $at)) !== false) {
            $at = $found + 6;
            $type = self::union($doc, $at, $space);
            if (preg_match('/\G\s*\$(\w+)/', $doc, $name, 0, $at) === 1) {
                $said[$name[1]] = $type;
            }
        }
        $parameters = [];
        foreach ($constructor->getParameters() as $parameter) {
            $json = $parameter->getName();
            foreach ($parameter->getAttributes() as $attribute) {
                if (str_ends_with($attribute->getName(), '\_Json')) {
                    $json = (string) ($attribute->getArguments()[0] ?? $json);
                }
            }
            $declared = (string) $parameter->getType();
            $position = 0;
            $type = $said[$parameter->getName()] ?? self::union($declared, $position, '');
            $parameters[] = [$parameter, $json, $type];
        }
        return $parameters;
    }

    /**
     * The type `text` writes from `at`, as phpstan reads one, each name of
     * a class resolved in the namespace `space`.
     *
     * @return array{string, mixed}
     */
    private static function union(string $text, int &$at, string $space): array
    {
        $parts = [self::part($text, $at, $space)];
        while (self::take($text, $at, '|')) {
            $parts[] = self::part($text, $at, $space);
        }
        return count($parts) === 1 ? $parts[0] : ['union', $parts];
    }

    /**
     * One part of a union.
     *
     * @return array{string, mixed}
     */
    private static function part(string $text, int &$at, string $space): array
    {
        if (self::take($text, $at, '?')) {
            return ['union', [self::part($text, $at, $space), ['scalar', 'null']]];
        }
        foreach (["'", '"'] as $quote) {
            if (self::take($text, $at, $quote)) {
                return ['literal', self::quoted($text, $at, $quote)];
            }
        }
        if (preg_match('/\G-?\d+/', $text, $number, 0, $at) === 1) {
            $at += strlen($number[0]);
            return ['literal', (int) $number[0]];
        }
        preg_match('/\G\\\\?[A-Za-z_][A-Za-z0-9_\\\\]*/', $text, $word, 0, $at);
        $name = $word[0] ?? '';
        $at += strlen($name);
        if ($name === 'list' && self::take($text, $at, '<')) {
            $item = self::union($text, $at, $space);
            self::take($text, $at, '>');
            return ['list', $item];
        }
        if ($name === 'array' && self::take($text, $at, '<')) {
            self::union($text, $at, $space);
            self::take($text, $at, ',');
            $member = self::union($text, $at, $space);
            self::take($text, $at, '>');
            return ['map', $member];
        }
        if ($name === 'array' && self::take($text, $at, '{')) {
            $items = [self::union($text, $at, $space)];
            while (self::take($text, $at, ',')) {
                $items[] = self::union($text, $at, $space);
            }
            self::take($text, $at, '}');
            return ['tuple', $items];
        }
        if (in_array($name, ['int', 'float', 'string', 'bool', 'true', 'false', 'null', 'mixed', 'array'], true)) {
            return ['scalar', $name];
        }
        if (str_starts_with($name, '\\') || $space === '') {
            return ['class', ltrim($name, '\\')];
        }
        return ['class', $space . '\\' . $name];
    }

    /** The text of a literal in `quote`, from after its opening quote, read past its closing one. */
    private static function quoted(string $text, int &$at, string $quote): string
    {
        $read = '';
        $length = strlen($text);
        while ($at < $length && $text[$at] !== $quote) {
            $character = $text[$at];
            $next = $text[$at + 1] ?? '';
            $at++;
            if ($character !== '\\') {
                $read .= $character;
                continue;
            }
            if ($quote === "'") {
                $read .= ($next === "'" || $next === '\\') ? $next : '\\' . $next;
                $at++;
                continue;
            }
            $at++;
            if ($next === 'u' && preg_match('/\G\{([0-9a-fA-F]+)\}/', $text, $code, 0, $at) === 1) {
                $read .= mb_chr((int) hexdec($code[1]), 'UTF-8');
                $at += strlen($code[0]);
                continue;
            }
            $read .= match ($next) {
                'n' => "\n",
                'r' => "\r",
                't' => "\t",
                default => $next,
            };
        }
        $at++;
        return $read;
    }

    /** Whether `mark` is next in `text`, past any space, and moves `at` past it where it is. */
    private static function take(string $text, int &$at, string $mark): bool
    {
        while (($text[$at] ?? '') === ' ') {
            $at++;
        }
        if (substr($text, $at, strlen($mark)) !== $mark) {
            return false;
        }
        $at += strlen($mark);
        return true;
    }
}"#;

/// What the reader and the writer say of a value a union was not generated
/// with, where the types are open: each a place in [`JSON_BODY`] and its
/// text.
const OPENED: [(&str, &str); 3] = [
    (
        "@READ@",
        r"        $known = self::known($class);
        if ($known !== null) {
            return self::other($class, $known, $value);
        }
",
    ),
    (
        "@WRITTEN@",
        r"        if (self::known($value::class) !== null) {
            return is_array($value->value) ? (object) $value->value : $value->value;
        }
",
    ),
    (
        "@OTHER@",
        r"    /**
     * What the class `class` of a value its union was not generated with is
     * told apart by, as `#[_Known]` gives it: what the union names, and the
     * tag it does under where it has one. Null for any other class.
     *
     * @return array{list<string>, ?string}|null
     */
    private static function known(string $class): ?array
    {
        $constructor = class_exists($class) ? (new \ReflectionClass($class))->getConstructor() : null;
        foreach ($constructor?->getParameters() ?? [] as $parameter) {
            foreach ($parameter->getAttributes() as $attribute) {
                if (str_ends_with($attribute->getName(), '\_Known')) {
                    $arguments = $attribute->getArguments();
                    return [$arguments[0], $arguments[1] ?? null];
                }
            }
        }
        return null;
    }

    /**
     * Whether `value` is one the union of `class` does not name, `known`
     * says, and what it reads as: itself, whole. One it does name is of a
     * variant of its own or of none.
     *
     * @param array{list<string>, ?string} $known
     * @return array{bool, mixed}
     */
    private static function other(string $class, array $known, mixed $value): array
    {
        [$names, $tag] = $known;
        $members = $value instanceof \stdClass ? get_object_vars($value) : null;
        if ($tag !== null) {
            $said = $members[$tag] ?? null;
        } else {
            $said = $members === null ? $value : (count($members) === 1 ? (string) array_key_first($members) : null);
        }
        if (!is_string($said) || in_array($said, $names, true)) {
            return [false, null];
        }
        return [true, new $class(self::plain($value))];
    }

",
    ),
];

/// `Json.php`'s doc.
const JSON_DOC: &str = "The JSON of the types, read into them and written from them by their constructors: each parameter's type as phpstan reads it in the constructor's doc, or as PHP declares it where the doc says nothing, its name in the JSON as `#[_Json]` gives it, and a field left out as `_Unset`.\n\n@internal";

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
    for call in calls {
        client.blank();
        operation(&mut client, call, namespace, model);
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
    if calls.iter().any(|call| call.events().is_some()) {
        for (path, text) in [
            ("Events.php", streamed::EVENTS),
            ("Opened.php", streamed::OPENED),
            ("Streams.php", streamed::STREAMS),
        ] {
            let mut file = head();
            file.line(text);
            files.push((path, file));
        }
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
    client.open("public function __construct(");
    client.line("private Transport $transport,");
    client.line("#[\\SensitiveParameter]");
    client.line("private ?string $credential = null,");
    client.dedent();
    client.open(") {");
    client.close("}");
    client.blank();
    client.line(DEBUG_INFO);
    client.blank();
    client.doc("The header of the credential, where the client holds one.\n\n@return array<string, string>");
    client.line("private function _credentialed(): array");
    client.open("{");
    client.line(&format!(
        "return $this->credential === null ? [] : [{} => {}$this->credential];",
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
    tags.push_str(&self::tags(call, class));
    let doc = operation
        .doc
        .as_deref()
        .map_or_else(|| tags.clone(), |doc| format!("{doc}\n\n{tags}"));
    writer.doc(&doc);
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
        parameters.push(format!("{} $body", class(body)));
    }
    parameters.extend(call.optional.iter().map(|name| typed(name, false)));
    let answer = match single {
        _ if call.events().is_some() => "Events".to_owned(),
        Some(single) => single
            .answer
            .as_ref()
            .map_or_else(|| "void".to_owned(), |(name, _)| class(name)),
        None => "array".to_owned(),
    };
    let name = named(Language::Php, &operation.name, Casing::Camel, Place::Member);
    writer.line(&format!(
        "public function {name}({}): {answer}",
        parameters.join(", ")
    ));
}

/// Writes the method of `call`, whose types are in `namespace`'s `Types`, as
/// `model` has them.
fn operation(writer: &mut Writer, call: &Call<'_>, namespace: &str, model: Option<&Model>) {
    let operation = call.operation;
    let class = |name: &str| class(name, namespace, model);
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
    let accept = if call.events().is_some() {
        "'accept' => 'text/event-stream'"
    } else {
        "'accept' => 'application/json'"
    };
    let (headers, body) = match &operation.body {
        Some(body) => {
            writer.line(&format!(
                "$_body = Json::write({}, $body);",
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
    let method = literal(Language::Php, operation.method.as_str());
    if let Some((name, _)) = call.events() {
        writer.open("if (!$this->transport instanceof Streams) {");
        writer.line("throw new \\LogicException('the transport does not stream an answer');");
        writer.close("}");
        writer.line(&format!(
            "[$_status, $_headers, $_body] = $this->transport->open({method}, $_target, {headers}, {body});"
        ));
        writer.open("if ($_status < 200 || $_status > 299) {");
        writer.line("$_answer = is_string($_body) ? $_body : '';");
        writer.line(&failed(call));
        writer.close("}");
        writer.open(
            "return new Events(new Opened($_status, $_headers, $_body), static function (string $_data) use ($_status) {",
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
        return;
    }
    writer.line(&format!(
        "[$_status, $_answer] = $this->transport->send({method}, $_target, {headers}, {body});"
    ));
    writer.open("if ($_status < 200 || $_status > 299) {");
    writer.line(&failed(call));
    writer.close("}");
    returned(writer, call, &class);
    writer.close("}");
}

/// The classes a body or an answer of the type `name` is of, among
/// `namespace`'s `Types` as `model` has them: an object or one of a few,
/// each a class, parted by `|`.
fn class(name: &str, namespace: &str, model: Option<&Model>) -> String {
    let named = model.and_then(|model| objects(model, Language::Php, name));
    let classes = named.unwrap_or_else(|| vec![name.to_owned()]).into_iter();
    let classes = classes.map(|name| format!("\\{namespace}\\Types\\{name}"));
    classes.collect::<Vec<String>>().join("|")
}

/// The tags of the doc of `call`'s method: what it returns where it has
/// several successes, as phpstan reads it, and what it throws.
fn tags(call: &Call<'_>, class: &impl Fn(&str) -> String) -> String {
    let throws = "@throws ClientError";
    if let Some((name, _)) = call.events() {
        return format!("@return Events<{}>\n{throws}", class(name));
    }
    if call.single().is_some() {
        return throws.to_owned();
    }
    let each: Vec<String> = call
        .answers
        .iter()
        .map(|answered| {
            let body = answered
                .answer
                .as_ref()
                .map_or_else(|| "null".to_owned(), |(name, _)| class(name));
            format!("array{{status: {}, body: {body}}}", answered.status)
        })
        .collect();
    format!("@return {}\n{throws}", each.join("|"))
}

/// Writes what the method of `call` returns, from `$_status` and
/// `$_answer`, each class of a body as `class` names them.
fn returned(writer: &mut Writer, call: &Call<'_>, class: &impl Fn(&str) -> String) {
    let read = |writer: &mut Writer, name: &str| {
        let class = class(name);
        writer.line(&format!(
            "$_read = Json::read({}, $_answer);",
            literal(Language::Php, &class)
        ));
        let each = class
            .split('|')
            .map(|class| format!("$_read instanceof {class}"));
        let read = each.collect::<Vec<String>>().join(" || ");
        writer.open(&format!("if (!({read})) {{"));
        writer.line("throw new ClientError($_status, $_answer, 'the answer is not of its type');");
        writer.close("}");
    };
    if let Some(single) = call.single() {
        if let Some((name, _)) = &single.answer {
            read(writer, name);
            writer.line("return $_read;");
        }
        return;
    }
    for answered in &call.answers {
        let status = answered.status;
        writer.open(&format!("if ($_status === {status}) {{"));
        let body = match &answered.answer {
            Some((name, _)) => {
                read(writer, name);
                "$_read"
            }
            None => "null",
        };
        writer.line(&format!("return ['status' => {status}, 'body' => {body}];"));
        writer.close("}");
    }
    writer.line(&failed(call));
}
