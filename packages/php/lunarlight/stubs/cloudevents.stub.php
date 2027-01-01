<?php

// The classes ext-lunarlight registers for `cloudevents`, as PHP declares them, for an analysis and
// for an editor, under `Lunarlight\CloudEvents\`. A plain value is a `readonly` property, which the
// extension serves by a getter; what may hold a credential is behind a method. It is never loaded:
// the extension defines these classes. The extension's `tests/StubTest.php` holds each class,
// property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\CloudEvents {
    use Lunarlight\Http\Headers;
    use Lunarlight\Http\Request;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** Why something is no event of CloudEvents 1.0, by the name each has in every language. */
    enum Reason: string
    {
        /** The document is not JSON. */
        case Json = 'json';

        /** An attribute, a member of an object or the `Content-Type` is given twice. */
        case Repeated = 'repeated';

        /** There are more bytes than are read. */
        case TooLarge = 'too_large';

        /** The JSON nests deeper than is read. */
        case TooDeep = 'too_deep';

        /** An event has more extensions than are taken. */
        case TooManyExtensions = 'too_many_extensions';

        /** A batch holds more events than are read. */
        case TooManyEvents = 'too_many_events';

        /** An event is not a JSON object. */
        case NotAnEvent = 'not_an_event';

        /** A batch is not a JSON array. */
        case NotABatch = 'not_a_batch';

        /** The message is in an event format that is not JSON. */
        case Mode = 'mode';

        /** A required attribute is missing. */
        case Missing = 'missing';

        /** The attribute is empty, which only one that is left out may say. */
        case Empty = 'empty';

        /** The version is one nobody here reads: only `1.0` is. */
        case SpecVersion = 'spec_version';

        /**
         * A name is no attribute's: not of lower-case letters and digits, too long, or one this event
         * cannot carry there.
         */
        case Name = 'name';

        /** The attribute is of a type it does not have. */
        case Type = 'type';

        /** The attribute holds a character no attribute may. */
        case Characters = 'characters';

        /** The header of the attribute is not ASCII, or its escapes write no text. */
        case Escape = 'escape';

        /** The attribute is no URI, or no reference to one. */
        case Uri = 'uri';

        /** The attribute is no media type. */
        case MediaType = 'media_type';

        /** The attribute is no moment as RFC 3339 writes one. */
        case Time = 'time';

        /** The data is not of the kind its media type says it is. */
        case Data = 'data';

        /** The event has both `data` and `data_base64`. */
        case BothData = 'both_data';

        /** The data is not in base64. */
        case Base64 = 'base64';

        /** The data is a text its media type gives another character encoding than UTF-8. */
        case Charset = 'charset';
    }

    /** How a message carries events. */
    enum Mode: string
    {
        /** One event, its attributes in headers and its data the body. */
        case Binary = 'binary';

        /** One event, whole in the body as a document. */
        case Structured = 'structured';

        /**
         * Any number of events, in the body as one document. A sender uses it only where its receiver
         * asked for it.
         */
        case Batched = 'batched';
    }

    /** What an event's data is. */
    enum DataKind: string
    {
        /** A value of JSON, as the text that writes it. */
        case Json = 'json';

        /** A text of another media type. */
        case Text = 'text';

        /** Bytes. */
        case Bytes = 'bytes';
    }

    /**
     * Why something is no event of CloudEvents 1.0: the reason, the attribute it is about, and the
     * place of its event in a batch. It holds no value of an attribute and nothing of the data, so it
     * may be printed. Only the extension makes one. Where the extension carries `problem`, it explains
     * itself as the problem its reader sees.
     */
    final class CloudEventError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /**
         * The attribute it is about, where it is about one whose name can be given: a name that is no
         * attribute's is not quoted.
         */
        public readonly ?string $attribute;

        /** The place of the event it is about in its batch, the first being 0. */
        public readonly ?int $event;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with the refusal's message as its detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * How much is read: the bytes of a document, or of a message with its attributes, how deep its
     * JSON nests, the extensions of one event, and the events of a batch.
     */
    final class Limits
    {
        /** The crate's own limits: 1 MiB, 128 deep, 64 extensions and 1000 events. */
        public function __construct()
        {
        }

        /**
         * The same limits, reading at most `bytes` bytes.
         *
         * @throws ValueError where it is below 0
         */
        public function bytes(int $bytes): self
        {
        }

        /**
         * The same limits, reading JSON nested at most `depth` deep.
         *
         * @throws ValueError where it is below 0
         */
        public function depth(int $depth): self
        {
        }

        /**
         * The same limits, taking at most `extensions` extensions of an event.
         *
         * @throws ValueError where it is below 0
         */
        public function extensions(int $extensions): self
        {
        }

        /**
         * The same limits, reading at most `events` events of a batch.
         *
         * @throws ValueError where it is below 0
         */
        public function events(int $events): self
        {
        }

        /** The most bytes read. */
        public function mostBytes(): int
        {
        }

        /** How deep the JSON read may nest. */
        public function mostDepth(): int
        {
        }

        /** The most extensions one event has. */
        public function mostExtensions(): int
        {
        }

        /** The most events a batch holds. */
        public function mostEvents(): int
        {
        }
    }

    /**
     * What an event is about: a value of JSON, a text or bytes, shown by its kind and its length
     * alone. Only an event hands one over.
     */
    final class Data
    {
        /** What it is. */
        public readonly DataKind $kind;

        /** How many bytes it is. */
        public readonly int $length;

        private function __construct()
        {
        }

        /**
         * The text of a value of JSON, as its producer wrote it, or of a text, and `null` for bytes.
         */
        public function text(): ?string
        {
        }

        /** Its bytes, a text's in UTF-8. */
        public function bytes(): string
        {
        }
    }

    /**
     * An event of CloudEvents 1.0, each of its attributes held to the specification's rule for it, so
     * an event there is can be written. It shows its id and its type, and everything else is behind a
     * method.
     */
    final class Event
    {
        /** The version of the specification an event is written as. */
        public const string SPEC_VERSION = '1.0';

        /** What tells it from every other event of its source. */
        public readonly string $id;

        /** What happened. */
        public readonly string $type;

        /**
         * The event `id` of `source`, of the type `type`: what tells it from every other event of its
         * source, a reference to a URI that says where it happened, and what happened.
         *
         * @throws CloudEventError where one is empty or not to its rule
         * @throws TypeError where a text is no UTF-8
         */
        public function __construct(string $id, #[SensitiveParameter] string $source, string $type)
        {
        }

        /**
         * The event `document` writes in JSON, read within `limits` or the crate's own.
         *
         * @throws CloudEventError where it is not JSON, not an event, or past a limit
         */
        public static function fromJson(#[SensitiveParameter] string $document, ?Limits $limits = null): self
        {
        }

        /**
         * The events of the batch `document` writes in JSON, in their order, read whole or not at all.
         *
         * @return list<self>
         * @throws CloudEventError where it is not JSON, not a batch, or past a limit, or an event of it
         *                         is none, whose place it names
         */
        public static function batchFromJson(#[SensitiveParameter] string $document, ?Limits $limits = null): array
        {
        }

        /**
         * What is answered for each event of the batch `document` writes in JSON, in their order: the
         * event, or the refusal that says why it is none, which is answered and not thrown.
         *
         * @return list<self|CloudEventError>
         * @throws CloudEventError where there is no batch to read events from
         */
        public static function eachOfBatch(#[SensitiveParameter] string $document, ?Limits $limits = null): array
        {
        }

        /** The event as a JSON document, compact. */
        public function toJson(): string
        {
        }

        /**
         * `events` as the JSON document of a batch.
         *
         * @param list<self> $events
         * @throws TypeError where a member is no `Event`
         */
        public static function batchToJson(array $events): string
        {
        }

        /**
         * The same event, about `subject`.
         *
         * @throws CloudEventError where it is empty or holds a character none may
         * @throws TypeError where a text is no UTF-8
         */
        public function withSubject(#[SensitiveParameter] string $subject): self
        {
        }

        /**
         * The same event, at `time`, written as RFC 3339 writes a moment.
         *
         * @throws CloudEventError where it is no such moment
         * @throws TypeError where a text is no UTF-8
         */
        public function withTime(string $time): self
        {
        }

        /**
         * The same event, its data as the schema at the URI `schema` has it.
         *
         * @throws CloudEventError where it is no absolute URI, or has a fragment
         * @throws TypeError where a text is no UTF-8
         */
        public function withSchema(#[SensitiveParameter] string $schema): self
        {
        }

        /**
         * The same event, whose extension `name` is `value`.
         *
         * @throws CloudEventError where `name` is no extension's or `value` holds a character none may
         * @throws ValueError where `value` is an integer that 32 bits do not hold
         * @throws TypeError where `value` is of another type, or no UTF-8
         */
        public function withExtension(string $name, #[SensitiveParameter] bool|int|string $value): self
        {
        }

        /**
         * The same event, whose data is the value of JSON `json` writes, passed on byte for byte, of
         * the media type `media` or of none, which is JSON's.
         *
         * @throws CloudEventError where `json` is not JSON, writes a name twice or nests too deep, or
         *                         `media` is not JSON's
         * @throws TypeError where a text is no UTF-8
         */
        public function withJson(#[SensitiveParameter] string $json, ?string $media = null): self
        {
        }

        /**
         * The same event, whose data is `text`, of the media type `media`.
         *
         * @throws CloudEventError where `media` is no media type, or is JSON's
         * @throws TypeError where a text is no UTF-8
         */
        public function withText(#[SensitiveParameter] string $text, string $media): self
        {
        }

        /**
         * The same event, whose data is `bytes`, of the media type `media` where it is given.
         *
         * @throws CloudEventError where `media` is no media type
         * @throws TypeError where `media` is no UTF-8
         */
        public function withBytes(#[SensitiveParameter] string $bytes, ?string $media = null): self
        {
        }

        /**
         * The same event with no data, and with the media type `media` where it is given.
         *
         * @throws CloudEventError where `media` is no media type
         * @throws TypeError where `media` is no UTF-8
         */
        public function withoutData(?string $media = null): self
        {
        }

        /** Where it happened: a reference to a URI. */
        public function source(): string
        {
        }

        /**
         * The media type of its data, or `null` where it says none: data that is JSON is then
         * `application/json`.
         */
        public function contentType(): ?string
        {
        }

        /** The schema its data is as, or `null`. */
        public function schema(): ?string
        {
        }

        /** The thing of its source it is about, or `null`. */
        public function subject(): ?string
        {
        }

        /** When it happened, as its producer wrote it, or `null`. */
        public function time(): ?string
        {
        }

        /** The extension `name`, or `null` where it has none of that name. */
        public function extension(string $name): bool|int|string|null
        {
        }

        /**
         * Each extension, `[$name, $value]`, in the order of their names, one nobody here knows among
         * them.
         *
         * @return list<array{string, bool|int|string}>
         */
        public function extensions(): array
        {
        }

        /** Its data, or `null` where it has none. */
        public function data(): ?Data
        {
        }
    }

    /** The headers and the body that carry events, for a request or a response alike. */
    final class Message
    {
        /** The media type of one event in JSON. */
        public const string EVENT_JSON = 'application/cloudevents+json';

        /** The media type of a batch of events in JSON. */
        public const string BATCH_JSON = 'application/cloudevents-batch+json';

        /** What the header of an attribute starts with. */
        public const string HEADER_PREFIX = 'ce-';

        private function __construct()
        {
        }

        /**
         * `event` in the binary mode: its attributes in headers, its data the body.
         *
         * @throws CloudEventError of {@see Reason::Mode} where the media type of its data is an event
         *                         format's, which would be read as the event, and of
         *                         {@see Reason::Charset} where its data is a text whose media type
         *                         names a character encoding other than UTF-8
         */
        public static function binary(Event $event): self
        {
        }

        /** `event` in the structured mode: the document it writes in the body. */
        public static function structured(Event $event): self
        {
        }

        /**
         * `events` in the batched mode, which is sent only to a receiver that asked for batches.
         *
         * @param list<Event> $events
         * @throws TypeError where a member is no `Event`
         */
        public static function batched(array $events): self
        {
        }

        /** Its headers: the media type of the body, and in the binary mode each attribute. */
        public function headers(): Headers
        {
        }

        /** Its body. */
        public function body(): string
        {
        }

        /**
         * `request` carrying the message: its body, and each of its headers in place of any the
         * request had of that name. The request shows the body by its length alone.
         */
        public function onto(Request $request): Request
        {
        }
    }

    /** What a message carried: the mode it was in, and its events. Only the extension makes one. */
    final class Received
    {
        /** The mode the message was in. */
        public readonly Mode $mode;

        private function __construct()
        {
        }

        /**
         * The events of the message whose headers are `headers` and whose body is `body`, a request's
         * or a response's, in whichever mode it is, read within `limits` or the crate's own. A header
         * that is no event's is passed over.
         *
         * @throws CloudEventError where they are no event of CloudEvents 1.0, or past a limit
         */
        public static function read(Headers $headers, #[SensitiveParameter] string $body, ?Limits $limits = null): self
        {
        }

        /**
         * The events, in their order: one, unless they came as a batch.
         *
         * @return list<Event>
         */
        public function events(): array
        {
        }
    }
}
