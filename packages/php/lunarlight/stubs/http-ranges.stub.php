<?php

// The classes ext-lunarlight registers for `http`, under `Lunarlight\Http\`, as PHP declares them,
// for an analysis and for an editor: methods, byte ranges, the client a proxy names and the request
// a local API admits. The stubs of `http` are a file for each part of it, `http-<part>.stub.php`. A
// plain value is a `readonly` property, which the extension serves by a getter; what may hold a
// credential is behind a method, and hands it over as a `Secret` or a `SecretText`. It is never
// loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds each
// class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use InvalidArgumentException;
    use Lunarlight\Ip\Address;
    use Lunarlight\Ip\Range;
    use Lunarlight\Problem;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** An HTTP method, by the name HTTP spells it with. */
    enum Method: string
    {
        /** `GET`: read it. */
        case Get = 'GET';

        /** `HEAD`: read what a `GET` would be answered with, but for the body. */
        case Head = 'HEAD';

        /** `POST`: hand it something to act on. */
        case Post = 'POST';

        /** `PUT`: replace it. */
        case Put = 'PUT';

        /** `PATCH`: change part of it. */
        case Patch = 'PATCH';

        /** `DELETE`: take it away. */
        case Delete = 'DELETE';
    }

    /**
     * One range a `Range` asks for: from a first byte to a last, from a first byte to the end, or
     * the last so many bytes. Only the extension makes one.
     */
    final class ByteRange
    {
        /** Its first byte, or `null` for a suffix. */
        public readonly ?string $first;

        /** Its last byte, or `null` where it runs to the end or is a suffix. */
        public readonly ?string $last;

        /** The length of a suffix, or `null` for any other range. */
        public readonly ?string $suffix;

        /** The range as a `Range` writes it after `bytes=`. */
        public readonly string $written;

        private function __construct()
        {
        }

        /**
         * The bytes from `first` to the end.
         *
         * @throws ValueError where `first` is no position
         */
        public static function startingAt(int|string $first): ByteRange
        {
        }

        /**
         * The bytes from `first` to `last`, both counted, or `null` where `last` is before `first`.
         *
         * @throws ValueError where either is no position
         */
        public static function span(int|string $first, int|string $last): ?ByteRange
        {
        }

        /**
         * The last `length` bytes, or `null` where `length` is 0.
         *
         * @throws ValueError where `length` is no position
         */
        public static function suffix(int|string $length): ?ByteRange
        {
        }

        /**
         * The part of a whole of `length` bytes it names, or `null` where none of the whole is in
         * it.
         *
         * @throws ValueError where `length` is no position
         */
        public function within(int|string $length): ?Part
        {
        }
    }

    /** The ranges of a `Range`, in the order it asks for them. Only the extension makes one. */
    final class ByteRanges
    {
        /** The most ranges a `Range` that is read asks for. */
        public const int MOST_RANGES = 100;

        /**
         * Its ranges, in order.
         *
         * @var list<ByteRange>
         */
        public readonly array $ranges;

        /** The field as a `Range` writes it. */
        public readonly string $written;

        private function __construct()
        {
        }

        /**
         * `field`, a `Range`, read.
         *
         * @throws ByteRangeError of `unit`, `malformed`, `number`, `backwards` or `too_many`, at
         *                        the byte of the field the fault is at
         */
        public static function read(#[SensitiveParameter] string $field): ByteRanges
        {
        }

        /**
         * How a server answers them for a whole of `length` bytes.
         *
         * @throws ValueError where `length` is no position
         */
        public function answer(int|string $length): RangeAnswer
        {
        }

        /**
         * How a server answers a request made with `method` and `headers` for a whole of `length`
         * bytes: the whole to any method but `GET`, and where the request has no `Range`, more than
         * one, or one that cannot be read; and otherwise as `answer()` does.
         *
         * @throws ValueError where `length` is no position
         */
        public static function answering(
            Method $method,
            Headers $headers,
            int|string $length,
        ): RangeAnswer {
        }
    }

    /** A part of a whole: its first and last byte, both counted. Only the extension makes one. */
    final class Part
    {
        /** Its first byte. */
        public readonly string $first;

        /** Its last byte. */
        public readonly string $last;

        /** How many bytes it is. */
        public readonly string $length;

        private function __construct()
        {
        }

        /**
         * The bytes from `first` to `last`, or `null` where `last` is before `first`.
         *
         * @throws ValueError where either is no position
         */
        public static function of(int|string $first, int|string $last): ?Part
        {
        }
    }

    /**
     * What a `Content-Range` says: the part sent and the whole's length, or, in a `416`, the
     * whole's length alone. Only the extension makes one.
     */
    final class ContentRange
    {
        /** The part sent, or `null` in a `416`'s. */
        public readonly ?Part $part;

        /** The whole's length, or `null` where it is not said. */
        public readonly ?string $complete;

        /** The field as a `Content-Range` writes it. */
        public readonly string $written;

        private function __construct()
        {
        }

        /**
         * `field`, a `Content-Range`, read.
         *
         * @throws ByteRangeError as `ByteRanges::read()` has it, or of `beyond` where the whole
         *                        ends before the part
         */
        public static function read(#[SensitiveParameter] string $field): ContentRange
        {
        }

        /**
         * The range of `part` of a whole of `complete` bytes, or of a whole of a length not said
         * where it is `null`; `null` where the whole ends before the part.
         *
         * @throws ValueError where `complete` is no position
         */
        public static function of(Part $part, int|string|null $complete): ?ContentRange
        {
        }

        /**
         * The range of a `416`, which names the whole's length alone.
         *
         * @throws ValueError where `complete` is no position
         */
        public static function unsatisfied(int|string $complete): ContentRange
        {
        }
    }

    /**
     * How a server answers a request for ranges of a whole of known length: its status, `200` for
     * the whole, `206` for one part or `416` where no part asked for is there, and the
     * `Content-Range` it answers with. Only the extension makes one.
     */
    final class RangeAnswer
    {
        /** The status it is answered with. */
        public readonly int $status;

        /** The `Content-Range` it is answered with, or `null` for the whole. */
        public readonly ?ContentRange $contentRange;

        private function __construct()
        {
        }
    }

    /** Why a `Range` or a `Content-Range` is not read. */
    enum ByteRangeKind: string
    {
        /** Its unit is not `bytes`. */
        case Unit = 'unit';

        /** It is not written as RFC 9110 writes one. */
        case Malformed = 'malformed';

        /** A number is past 64 bits. */
        case Number = 'number';

        /** A range ends before it starts. */
        case Backwards = 'backwards';

        /** The whole ends before the part. */
        case Beyond = 'beyond';

        /** It asks for more ranges than are read. */
        case TooMany = 'too_many';
    }

    /**
     * A `Range` or a `Content-Range` that is not read: why, and the byte of the field the fault is
     * at.
     */
    final class ByteRangeError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly ByteRangeKind $reason;

        /** The byte the fault is at, the first being 0. */
        public readonly int $at;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): ByteRangeKind
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        public function explain(Problem\Code $code): Problem\Problem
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

    /** The header a caller's proxies name each client in. */
    enum Forwarding: string
    {
        /**
         * `Forwarded` (RFC 7239), whose elements name each client by its `for`, with the scheme and
         * the host it asked for.
         */
        case Forwarded = 'Forwarded';

        /** `X-Forwarded-For`, a list of addresses, each with or without a port. */
        case XForwardedFor = 'X-Forwarded-For';
    }

    /** The readers of what a proxy in front of a server says. */
    final class Proxy
    {
        private function __construct()
        {
        }

        /**
         * The client of a request that connected from `peer` with `headers`, as the proxies whose
         * addresses are in `trusted`, a list of `Range`s, tell it in the header `forwarding` names.
         * Where `peer` is no proxy the caller trusts, it is the client; otherwise the list is read
         * from the right, and the first address no trusted proxy is at is the client. Where an
         * entry cannot be read, the walk stops at the last address it read.
         *
         * @param list<Range> $trusted
         * @throws TypeError where a member of `trusted` is no `Range`
         */
        public static function client(
            Address $peer,
            Headers $headers,
            Forwarding $forwarding,
            array $trusted,
        ): Client {
        }

        /**
         * `headers` without those of one connection: each hop-by-hop header, and each that
         * `Connection` lists, whatever the case of its name, but those the server behind a proxy
         * decides by (`Authorization`, `Cookie`, `Host`, `Forwarded`, the `X-Forwarded-` headers,
         * `X-Real-IP` and the `Content-` headers of the body), which no `Connection` strips.
         */
        public static function endToEnd(Headers $headers): Headers
        {
        }
    }

    /**
     * The client a request came from, as far as the proxies a caller trusts tell it. Only the
     * extension makes one.
     */
    final class Client
    {
        /** The client's address, an IPv4-mapped one as the IPv4 address it maps. */
        public readonly Address $address;

        /**
         * The scheme the client asked with, in lower case, where the proxy that names it said so in
         * a `Forwarded` element, or `null`.
         */
        public readonly ?string $proto;

        /**
         * The `Host` the client asked for, as the proxy that names it wrote it in a `Forwarded`
         * element, or `null`.
         */
        public readonly ?string $host;

        private function __construct()
        {
        }
    }

    /**
     * Where a local API listens: its port, whether it is served over TLS, whether it is offered
     * past this machine, the names it answers to besides loopback's, and how strictly it reads
     * those. Only the extension makes one.
     */
    final class Listening
    {
        /** The port it listens on. */
        public readonly int $port;

        private function __construct()
        {
        }

        /**
         * Listening on this machine and nowhere else, at `port`, over plain HTTP.
         *
         * @throws ValueError where `port` is no port
         */
        public static function here(int $port): Listening
        {
        }

        /** The same, served over TLS, so that a `Host` naming no port names 443. */
        public function encrypted(): Listening
        {
        }

        /**
         * The same, offered past this machine, so that a host written as an address answers too.
         */
        public function beyond(): Listening
        {
        }

        /**
         * The same, answering to `127.0.0.1` and `[::1]` alone of the loopback addresses, as they are
         * written: not to another of them or another spelling. And a `Host` or an `Origin` that names
         * no port is refused, whatever its scheme's is. A browser leaves out port 80 or 443, so one
         * reaches an API held strictly at another port alone. `localhost`, a name under it and what
         * `beyond` and `named` add answer still, with the port.
         */
        public function strictly(): Listening
        {
        }

        /**
         * The same, answering to `name` too, compared without regard to case or the dot of the
         * root.
         */
        public function named(HostName $name): Listening
        {
        }

        /**
         * Whether a request to `$url` is to this machine itself, which no network carries: an `http`
         * or `https` URL whose host is `localhost` or a name under it, or a loopback address,
         * whatever its port. It is told by the host as it is written.
         */
        public static function staysHere(#[SensitiveParameter] string $url): bool
        {
        }

        /**
         * That a request with `headers` came to where this listens: one `Host`, naming a name it
         * answers to at its port, and at most one `Origin`, `http` or `https` and nothing but the
         * scheme and the authority, naming the same. A request with no `Origin` is refused where
         * its `Sec-Fetch-Site` says `cross-site`.
         *
         * @throws NotHere of `host` or `origin` where it did not
         */
        public function admits(Headers $headers): void
        {
        }

        /**
         * That the one `Host` of `headers` names a name this answers to at its port, whatever the
         * `Origin` says: for a service that lets pages of other origins ask it, as its own CORS
         * says, and has still to refuse a name rebound to it.
         *
         * @throws NotHere of `host` where it does not
         */
        public function admitsHost(Headers $headers): void
        {
        }

        /**
         * That the `Origin` of `headers`, where it has one, names an origin this listens at,
         * whatever the `Host` says: for a server behind a proxy that writes the `Host` itself. On
         * its own it stops no name rebound to this machine, so what stands before the server has
         * to hold the `Host`. A request with no `Origin` is held to its `Sec-Fetch-Site`, where it
         * has one: a browser that sends it for a navigation or an image of a page of another site
         * says `cross-site`, which is refused. A request with neither is let through.
         *
         * @throws NotHere of `origin` where it does not
         */
        public function admitsOrigin(Headers $headers): void
        {
        }
    }

    /** Why a local API does not answer a request. */
    enum NotHereKind: string
    {
        /** Its `Host` is not a name the API answers to at its port. */
        case Host = 'host';

        /**
         * Its `Origin` is not one the API answers, or it has none and its `Sec-Fetch-Site` says
         * `cross-site`.
         */
        case Origin = 'origin';
    }

    /** A request a local API does not answer: why. */
    final class NotHere extends RuntimeException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly NotHereKind $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): NotHereKind
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        public function explain(Problem\Code $code): Problem\Problem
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
}
