<?php

// The classes ext-lunarlight registers for `http`, under `Lunarlight\Http\`, as PHP declares them,
// for an analysis and for an editor: headers, host names, dates, an `Authorization` and a
// credential, percent-encoding, media types and structured fields. The stubs of `http` are a file
// for each part of it, `http-<part>.stub.php`. A plain value is a `readonly` property, which the
// extension serves by a getter; what may hold a credential is behind a method, and hands it over as
// a `Secret` or a `SecretText`. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use Countable;
    use DateTimeImmutable;
    use InvalidArgumentException;
    use Lunarlight\Problem;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * Headers in the order they were given: each name as written and its value as a `SecretText`,
     * so a token in one is shown redacted in every dump, and leaves only through `expose()`. A
     * header given that cannot be written as one header is not held, and `unsendable()` says why; a
     * client sends no request it names a fault for.
     */
    final class Headers implements Countable
    {
        /**
         * The headers of `headers`, each a pair of a name and a value, the value a text, a `Secret`
         * or a `SecretText`, given in order as `with()` gives each. A text is held as `received()`
         * holds one.
         *
         * @param list<array{string, string|Secret|SecretText}>|null $headers
         * @throws TypeError where a member is not such a pair
         */
        public function __construct(#[SensitiveParameter] ?array $headers = null) {}

        /**
         * The headers of a message that came from elsewhere, as a client or a framework read them,
         * each a pair of a name and a text. Nobody here knows which values are credentials, so each
         * is held as one, but for those of a header known to carry none, such as `Content-Type`.
         *
         * @param list<array{string, string}> $headers
         * @throws TypeError where a member is not a pair of texts of UTF-8
         */
        public static function received(#[SensitiveParameter] array $headers): Headers {}

        /**
         * As `received()`, each value the bytes it arrived as, each byte read as the character of
         * its own number, as Fetch reads a header: so a value past ASCII is read the same by every
         * client.
         *
         * @param list<array{string, string}> $headers
         * @throws TypeError where a member is not a pair of a text and a string
         */
        public static function receivedBytes(#[SensitiveParameter] array $headers): Headers {}

        /**
         * The same headers, with `name` after any of that name, where it can be written as one
         * header. A text is held as `received()` holds one: a secret but in a header known to carry
         * none, such as `Content-Type`. Where it cannot, it is not held, and `unsendable()` names
         * the fault.
         *
         * @throws TypeError where `value` is neither a text, a `Secret` nor a `SecretText`
         */
        public function with(
            string $name,
            #[SensitiveParameter]
            string|Secret|SecretText $value,
        ): Headers {}

        /**
         * The same headers, with `name` set to `value` alone, in place of every value it held, and
         * added as `with()` adds it.
         */
        public function replacing(
            string $name,
            #[SensitiveParameter]
            string|Secret|SecretText $value,
        ): Headers {}

        /** The first value of `name`, in any case, or `null` where there is none. */
        public function get(string $name): ?SecretText {}

        /**
         * Every value of `name`, in any case, in order.
         *
         * @return list<SecretText>
         */
        public function all(string $name): array {}

        /**
         * Each header as a pair of its name and its value, in order.
         *
         * @return list<array{string, SecretText}>
         */
        public function pairs(): array {}

        /** How many headers there are. */
        public function count(): int {}

        /**
         * Why these headers cannot be sent, as a `HeaderError`, or `null` where they can: the first
         * given that could not be written as one header, and otherwise the first held that cannot,
         * as one received may be.
         */
        public function unsendable(): ?HeaderError {}

        /**
         * Why `name: value` cannot be written as one header, as a `HeaderError`, or `null` where it
         * can: the name a token of RFC 9110, the value a field-value of it in ASCII, with no
         * control byte but a tab and no space or tab at either end. The rule every header given to
         * headers is held to, for whatever else writes one.
         */
        public static function unwritable(
            #[SensitiveParameter]
            string $name,
            #[SensitiveParameter]
            string $value,
        ): ?HeaderError {}

        /**
         * Why a header received, `name: value`, is not a header of RFC 9110, as a `HeaderError`, or
         * `null` where it is: as `unwritable()`, but a byte past ASCII is taken, as RFC 9110 lets a
         * message carry one.
         */
        public static function malformed(
            #[SensitiveParameter]
            string $name,
            #[SensitiveParameter]
            string $value,
        ): ?HeaderError {}

        /**
         * Whether `text` is a token of RFC 9110, whole: what a header's name, a method and a
         * parameter's name are written as.
         */
        public static function isToken(string $text): bool {}

        /**
         * What a dump shows of them: each name, and its value as it is shown, each secret in it
         * redacted.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array {}
    }

    /** What part of a header cannot be written as one header. */
    enum HeaderKind: string
    {
        /** The name is no token of RFC 9110. */
        case Name = 'name';

        /** The value is no field-value of RFC 9110 in ASCII. */
        case Value = 'value';
    }

    /**
     * A header that cannot be written as one header: what part, the byte of it the fault is at, and
     * the name of the secret the fault is in, where it is in one that has a name. It holds neither
     * the header's name nor its value, so it may be printed.
     */
    final class HeaderError extends InvalidArgumentException implements Problem\Explain
    {
        /** What is wrong. */
        public readonly HeaderKind $reason;

        /** The byte the fault is at, the first being 0. */
        public readonly int $at;

        /**
         * The name of the secret the fault is in, or `null` where it is in plain text, in a secret
         * with no name, or in a header's name. A secret's name is no secret: it tells whoever reads
         * the refusal which credential to mend.
         */
        public readonly ?string $secret;

        private function __construct() {}

        /** What is wrong. */
        public function reason(): HeaderKind {}

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string {}

        public function explain(Problem\Code $code): Problem\Problem {}
    }

    /**
     * A host name, checked: ASCII letters, digits and hyphens in labels of at most 63 bytes, at
     * most 253 in all, no label starting or ending with a hyphen, and a last label that is no
     * number, which a URL parser would read as an address. It is kept as written, and compared in
     * lower case without its root's dot. A host name carries no credential, so it is shown.
     */
    final class HostName
    {
        /** The most bytes of a host name. */
        public const int MOST_BYTES = 253;

        /** The most bytes of one label. */
        public const int MOST_LABEL_BYTES = 63;

        /** The name as it was written. */
        public readonly string $name;

        /** The name in lower case, without its root's dot: what it is compared by. */
        public readonly string $folded;

        /** Whether it was written with its root's dot, as `example.com.` is. */
        public readonly bool $rooted;

        /**
         * Its labels as written, the root left out.
         *
         * @var list<string>
         */
        public readonly array $labels;

        /** The special-use name it is or is under, as `specialUseOf()` says. */
        public readonly ?string $specialUse;

        /** The customary name it is or is under, as `customaryOf()` says. */
        public readonly ?string $customary;

        private function __construct() {}

        /**
         * `text`, where it is a host name.
         *
         * @throws HostNameError naming the first fault from the left and the byte it is at
         */
        public static function of(#[SensitiveParameter] string $text): HostName {}

        /**
         * The name of IANA's registry of special-use domain names, or `internal`, that `name` is or
         * is under, in lower case, or `null`: such a name leads nowhere on the internet.
         */
        public static function specialUseOf(string $name): ?string {}

        /**
         * The customary name of a local network, `lan` or `localdomain`, that `name` is or is
         * under, or `null`. A caller asks for these apart from the special-use names, as no
         * registry names them.
         */
        public static function customaryOf(string $name): ?string {}

        /**
         * Whether `other` names the same host: the same in lower case, with or without the root's
         * dot.
         */
        public function same(HostName $other): bool {}
    }

    /** Why a text is no host name. */
    enum HostNameFault: string
    {
        /** The text is empty. */
        case Empty = 'empty';

        /** The name is longer than 253 bytes. */
        case TooLong = 'too_long';

        /** A label is empty. */
        case EmptyLabel = 'empty_label';

        /** A label is longer than 63 bytes. */
        case LabelTooLong = 'label_too_long';

        /** A byte is no letter, digit or hyphen. */
        case Character = 'character';

        /** A label starts or ends with a hyphen. */
        case Hyphen = 'hyphen';

        /** The last label is a number, which a URL parser reads as an address. */
        case Numeric = 'numeric';
    }

    /** A text that is no host name: its first fault and the byte it is at. */
    final class HostNameError extends InvalidArgumentException implements Problem\Explain
    {
        /** What is wrong. */
        public readonly HostNameFault $reason;

        /** The byte the fault is at, the first being 0. */
        public readonly int $at;

        private function __construct() {}

        /** What is wrong. */
        public function reason(): HostNameFault {}

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string {}

        public function explain(Problem\Code $code): Problem\Problem {}
    }

    /**
     * The readers of a date, as a `DateTimeImmutable` in UTC. A date names a second, and so does
     * what it is read as.
     */
    final class HttpDate
    {
        private function __construct() {}

        /**
         * The moment `text` names as an HTTP date, the form every sender writes (RFC 9110, section
         * 5.6.7), with what RFC 5322 also allows of it, or `null` where it names none. The weekday
         * has to be one, but is not held against the date: services copy examples that name the
         * wrong one.
         */
        public static function read(string $text): ?DateTimeImmutable {}

        /**
         * The moment `text` names as a date of RFC 5322, as mail and RSS write one, or `null` where
         * it names none.
         */
        public static function mail(string $text): ?DateTimeImmutable {}
    }

    /**
     * The credentials of an `Authorization` (RFC 9110, section 11.6.2): a scheme, matched in any
     * case, and a token68 or parameters, each a `Secret`. Only the extension makes one.
     */
    final class Authorization
    {
        /** The most bytes of a value that is read. */
        public const int MOST_BYTES = 16384;

        /** The most parameters of a value that is read. */
        public const int MOST_PARAMETERS = 16;

        /** The scheme, as written. */
        public readonly string $scheme;

        private function __construct() {}

        /** The credentials `value` writes, or `null` where it writes none. */
        public static function parse(#[SensitiveParameter] string $value): ?Authorization {}

        /**
         * The credentials of the one `Authorization` of `headers`, or `null` where there is none,
         * more than one, or one that writes none.
         */
        public static function read(Headers $headers): ?Authorization {}

        /**
         * The `Basic` value of `user` and `password`, or `null` where the user holds a colon or
         * either a control character, which no service reads back as they were given.
         *
         * @throws ValueError where the password is not UTF-8
         */
        public static function basicHeader(
            #[SensitiveParameter]
            string $user,
            #[SensitiveParameter]
            Secret $password,
        ): ?SecretText {}

        /** Whether the scheme is `scheme`, in any case. */
        public function is(string $scheme): bool {}

        /** The token68, or `null` where the credentials are parameters. */
        public function token68(): ?Secret {}

        /** The value of the parameter `name`, in any case, or `null`. */
        public function parameter(string $name): ?Secret {}

        /**
         * Each parameter, its name in lower case and its value, in order.
         *
         * @return list<array{string, Secret}>
         */
        public function parameters(): array {}

        /** The token of a `Bearer`, or `null` for any other scheme. */
        public function bearer(): ?Secret {}

        /**
         * The user and the password of a `Basic`, or `null` for any other scheme, or one whose
         * token68 is not the two.
         *
         * @return array{Secret, Secret}|null
         */
        public function basic(): ?array {}

        /**
         * What a dump shows of them: the scheme and the names of the parameters, and nothing they
         * hold.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array {}
    }

    /**
     * A token or a key a header carries as it is, checked when it is given: printable ASCII and
     * spaces, with no space at an end, so no line end it was read with cuts its header short. Only
     * the extension makes one.
     */
    final class Credential
    {
        private function __construct() {}

        /**
         * `credential`, where a header can carry it as it is.
         *
         * @throws CredentialError naming the fault and its byte, and a ValueError where the secret
         *                         is not UTF-8
         */
        public static function of(#[SensitiveParameter] Secret $credential): Credential {}

        /** The header value that is the credential alone, such as an API key's. */
        public function value(): SecretText {}

        /**
         * The header value of the credential under `scheme`, such as `Bearer`: the scheme, a space
         * and the credential.
         *
         * @throws ValueError where `scheme` is no token of RFC 9110, which no header reads as a
         *                    scheme
         */
        public function under(string $scheme): SecretText {}

        /** The credential, for the caller that sends it otherwise than in a header. */
        public function secret(): Secret {}

        /**
         * What a dump shows of it: its redaction.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array {}
    }

    /** Why a credential cannot be written into a header as it is. */
    enum CredentialKind: string
    {
        /** It is empty. */
        case Empty = 'empty';

        /** A byte is not printable ASCII or a space, or a space is at an end. */
        case Character = 'character';
    }

    /**
     * A credential that cannot be written into a header as it is: why, and the byte of it the fault
     * is at.
     */
    final class CredentialError extends InvalidArgumentException implements Problem\Explain
    {
        /** What is wrong. */
        public readonly CredentialKind $reason;

        /** The byte the fault is at, the first being 0. */
        public readonly int $at;

        private function __construct() {}

        /** What is wrong. */
        public function reason(): CredentialKind {}

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string {}

        public function explain(Problem\Code $code): Problem\Problem {}
    }

    /**
     * One encoder that keeps the bytes it is told to, a lenient decoder for a text a service wrote,
     * and a strict one for a value that has to mean one thing. What is encoded or decoded may be a
     * token in a URL, so each is a `SensitiveParameter`.
     */
    final class Percent
    {
        private function __construct() {}

        /**
         * `bytes` percent-encoded, each byte escaped but the unreserved characters of RFC 3986, or
         * a form's where `form` is true (letters, digits and `*-._`), and the ASCII characters of
         * `kept`: a byte past ASCII is no character of a URL, is passed over in `kept`, and is
         * always escaped. A `%` among them keeps an escape that is in the text already, and escapes
         * a `%` that starts none.
         */
        public static function encode(
            #[SensitiveParameter]
            string $bytes,
            string $kept = '',
            bool $form = false,
        ): string {}

        /**
         * `bytes` as a form writes a value: letters, digits and `*-._` as they are, a space as `+`,
         * and every other byte escaped.
         */
        public static function form(#[SensitiveParameter] string $bytes): string {}

        /** The bytes `text` decodes to, read leniently: a `%` that starts no escape is itself. */
        public static function decode(#[SensitiveParameter] string $text): string {}

        /**
         * The text `text` decodes to, read strictly.
         *
         * @throws PercentError of `escape` at a `%` that starts no escape, or of `text` where the
         *                      bytes it decodes to are no UTF-8, at the byte of the text; it never
         *                      names the text
         */
        public static function decodeText(#[SensitiveParameter] string $text): string {}
    }

    /** Why a percent-encoded text does not mean one thing. */
    enum PercentKind: string
    {
        /** A `%` starts no escape. */
        case Escape = 'escape';

        /** The bytes it decodes to are no UTF-8. */
        case Text = 'text';
    }

    /**
     * A percent-encoded text that does not mean one thing: why, and the byte of the text the fault
     * is at.
     */
    final class PercentError extends InvalidArgumentException implements Problem\Explain
    {
        /** What is wrong. */
        public readonly PercentKind $reason;

        /** The byte the fault is at, the first being 0. */
        public readonly int $at;

        private function __construct() {}

        /** What is wrong. */
        public function reason(): PercentKind {}

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string {}

        public function explain(Problem\Code $code): Problem\Problem {}
    }

    /** How a media type is read. */
    enum MediaReading: string
    {
        /** As RFC 9110 writes one. */
        case Strict = 'strict';

        /**
         * Also taking a parameter with no value, or an unquoted value no token holds, as some
         * servers write them.
         */
        case Lenient = 'lenient';
    }

    /**
     * A media type: its type and subtype in lower case, its structured syntax suffix, and its
     * parameters, each name in lower case and its value as written. It carries no credential, so it
     * is shown. Only the extension makes one.
     */
    final class MediaType
    {
        /** JSON. */
        public const string JSON = 'application/json';

        /** A problem's document of RFC 9457. */
        public const string PROBLEM = 'application/problem+json';

        /** A form's fields. */
        public const string FORM = 'application/x-www-form-urlencoded';

        /** Bytes, of no other type. */
        public const string OCTET_STREAM = 'application/octet-stream';

        /** XML. */
        public const string XML = 'application/xml';

        /** Plain text. */
        public const string TEXT = 'text/plain';

        /** HTML. */
        public const string HTML = 'text/html';

        /** The most bytes of a field that is read. */
        public const int MOST_BYTES = 1024;

        /** Its type and subtype, in lower case: `application/json`. */
        public readonly string $essence;

        /** Its type, in lower case: `application`. */
        public readonly string $type;

        /** Its subtype, in lower case: `problem+json`. */
        public readonly string $subtype;

        /** Its structured syntax suffix, `json` of `problem+json`, or `null`. */
        public readonly ?string $suffix;

        /**
         * Each parameter, its name in lower case and its value as written, in order.
         *
         * @var list<array{string, string}>
         */
        public readonly array $parameters;

        /** It as a `Content-Type` writes it. */
        public readonly string $written;

        private function __construct() {}

        /** `text` read strictly as a media type, or `null` where it is none. */
        public static function parse(#[SensitiveParameter] string $text): ?MediaType {}

        /** `text` read as a media type as `reading` says, or `null` where it is none. */
        public static function read(
            #[SensitiveParameter]
            string $text,
            MediaReading $reading,
        ): ?MediaType {}

        /** Whether it is JSON, by name or by its `+json` suffix. */
        public function isJson(): bool {}

        /** Whether it is XML, by name or by its `+xml` suffix. */
        public function isXml(): bool {}

        /** The value of the parameter `name`, in any case, or `null`. */
        public function parameter(string $name): ?string {}
    }

    /**
     * The readers of a structured field. A text that is not wholly what is asked for is refused
     * whole, with the byte where reading stopped.
     */
    final class Structured
    {
        /** The most an integer is, either side of zero. */
        public const int MOST_INTEGER = 999999999999999;

        private function __construct() {}

        /**
         * `field` read as a dictionary: each member an `Item` or an `InnerList` by its key, in the
         * order its key was first written.
         *
         * @return array<string, Item|InnerList>
         * @throws StructuredError with the byte where reading stopped
         */
        public static function dictionary(#[SensitiveParameter] string $field): array {}

        /**
         * `field` read as a list: each member an `Item` or an `InnerList`, in order.
         *
         * @return list<Item|InnerList>
         */
        public static function list(#[SensitiveParameter] string $field): array {}

        /** `field` read as one item. */
        public static function item(#[SensitiveParameter] string $field): Item {}
    }

    /** An item: a bare item and its parameters. Only the extension makes one. */
    final class Item
    {
        /** The bare item. */
        public readonly Bare $bare;

        /**
         * Its parameters, each bare item by its key, in order.
         *
         * @var array<string, Bare>
         */
        public readonly array $parameters;

        private function __construct() {}
    }

    /** An inner list: its items and its own parameters. Only the extension makes one. */
    final class InnerList
    {
        /**
         * Its items, in order.
         *
         * @var list<Item>
         */
        public readonly array $items;

        /**
         * Its parameters, each bare item by its key, in order.
         *
         * @var array<string, Bare>
         */
        public readonly array $parameters;

        private function __construct() {}
    }

    /**
     * A bare item: a value without its parameters, of one of RFC 9651's kinds. A dump shows its
     * kind alone, as a byte sequence may be a signature. Only the extension makes one.
     */
    final class Bare
    {
        /**
         * Its kind, as RFC 9651 names it: `integer`, `decimal`, `string`, `token`, `bytes`,
         * `boolean`, `date` or `display`.
         */
        public readonly string $kind;

        private function __construct() {}

        /**
         * Its value: an integer as an `int`, a decimal as a `float`, a string, a token and a
         * display string as text, a byte sequence as its bytes, a boolean as a `bool`, and a date
         * as its seconds since 1970.
         */
        public function value(): int|float|string|bool {}

        /** A decimal's value in thousandths, exactly, or `null` for any other kind. */
        public function thousandths(): ?int {}

        /**
         * What a dump shows of it: its kind.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array {}
    }

    /** Why a structured field is not read or written. */
    enum StructuredFault: string
    {
        /** The text is not in RFC 9651's grammar. */
        case Malformed = 'malformed';

        /** The value is one RFC 9651 cannot write. */
        case Unwritable = 'unwritable';
    }

    /**
     * A structured field that is not read, and the byte where reading stopped, or a value that is
     * not written. It never quotes the field.
     */
    final class StructuredError extends InvalidArgumentException implements Problem\Explain
    {
        /** What is wrong. */
        public readonly StructuredFault $reason;

        /** The byte where reading stopped, or `null` for a value that is not written. */
        public readonly ?int $at;

        private function __construct() {}

        /** What is wrong. */
        public function reason(): StructuredFault {}

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string {}

        public function explain(Problem\Code $code): Problem\Problem {}
    }
}
