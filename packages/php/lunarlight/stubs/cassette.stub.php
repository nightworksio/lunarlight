<?php

// The classes ext-lunarlight registers for `cassette`, as PHP declares them, for an analysis and
// for an editor, under `Lunarlight\Cassette\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Cassette {
    use Lunarlight\Clock\Clock;
    use Lunarlight\Http\HttpError;
    use Lunarlight\Http\PathTemplate;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Http\UnansweredKind;
    use Lunarlight\Http\UnconnectedKind;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Redact\Keys;
    use Lunarlight\Redact\Shape;
    use Lunarlight\Secret\Secret;
    use Psr\Clock\ClockInterface;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use UnexpectedValueException;
    use ValueError;

    /** A text that is no cassette. Only the extension makes one. */
    final class ReadError extends UnexpectedValueException implements Explain, Refusal
    {
        /** The name of the refusal in every language: `not_json`, `too_long`, `version`, `invalid`. */
        public readonly string $reason;

        /** The name of the format a misspelt one most likely meant, where that is what is wrong. */
        public readonly ?string $meant;

        private function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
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
     * A scrub that hands nothing over. Neither it nor its message says the credential. Only the
     * extension makes one.
     */
    final class Refused extends RuntimeException implements Explain, Refusal
    {
        /**
         * The name of the refusal in every language: `leak` where a credential is still in the
         * cassette, and any other where the rules make no redactor or it cannot be written.
         */
        public readonly string $reason;

        /**
         * Where a credential still is, and nothing where that is not why.
         *
         * @var list<string>
         */
        public readonly array $places;

        private function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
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

    /** An exchange that had to be asked for and was not. Only the extension makes one. */
    final class Unused
    {
        /** Its place in the cassette, the first being 0. */
        public readonly int $place;

        /** Its request in a line, without its credentials. */
        public readonly string $request;

        private function __construct()
        {
        }
    }

    /**
     * A replay that strayed from its cassette. It names each request and exchange without its
     * credentials. Only the extension makes one.
     */
    final class Strayed extends RuntimeException implements Explain, Refusal
    {
        /**
         * Each request the cassette holds no answer to, in a line, in the order they were sent.
         *
         * @var list<string>
         */
        public readonly array $unmatched;

        /**
         * Each exchange that had to be asked for and was not.
         *
         * @var list<Unused>
         */
        public readonly array $unused;

        private function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
        }

        /** This error, explained as the engine explains it, as the problem `code`. */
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

    /** A body as a cassette holds it. Only the extension makes one. */
    final class Body
    {
        /** How many bytes it holds, or null where it was left out. */
        public readonly ?int $length;

        /** Whether scrubbing changed it. */
        public readonly bool $scrubbed;

        /** Why it was left out, `too_long` or `secret`, where it was. */
        public readonly ?string $omitted;

        private function __construct()
        {
        }

        /** Its bytes, or null where it was left out. */
        public function held(): ?string
        {
        }
    }

    /** A request as a cassette holds it. Only the extension makes one. */
    final class Asked
    {
        /** Its method, as HTTP spells it. */
        public readonly string $method;

        /** Its body. */
        public readonly Body $body;

        private function __construct()
        {
        }

        /** Its URL, with a marker where a secret stood. */
        public function url(): string
        {
        }

        /**
         * Each header as a pair of its name and its value, in order, with a marker where a secret
         * stood.
         *
         * @return list<array{string, string}>
         */
        public function headers(): array
        {
        }
    }

    /** A response as a cassette holds it. Only the extension makes one. */
    final class Answered
    {
        /** Its status. */
        public readonly int $status;

        /** Its body. */
        public readonly Body $body;

        private function __construct()
        {
        }

        /**
         * Each header as a pair of its name and its value, in order.
         *
         * @return list<array{string, string}>
         */
        public function headers(): array
        {
        }
    }

    /** A request, and the response it was answered or how it went unanswered. */
    final class Exchange
    {
        /** What was asked. */
        public readonly Asked $request;

        /** What it was answered, or null where it went unanswered. */
        public readonly ?Answered $response;

        /** How it went unanswered, or null where it was answered. */
        public readonly ?UnansweredKind $failure;

        /**
         * Why no connection was made, where that is how it went unanswered and the cassette says.
         */
        public readonly ?UnconnectedKind $unconnected;

        /** How long that took, in milliseconds, where it was kept. */
        public readonly ?int $latency;

        private function __construct()
        {
        }
    }

    /**
     * Recorded HTTP exchanges, read from the text of a file or handed over by a {@see Recorder}.
     * One written elsewhere may hold what a recorder here would have scrubbed, which
     * {@see Cassette::scrubbed()} takes out.
     */
    final class Cassette
    {
        /** The most bytes of a file that are read, unless it is told otherwise: 16 MiB. */
        public const int MOST_BYTES = 16777216;

        /** When it was recorded, as RFC 3339 writes an instant, where it says. */
        public readonly ?string $recordedAt;

        /**
         * The cassette the text of a file, `text`, holds, where that is no longer than `mostBytes`.
         *
         * @throws ReadError where the text is no cassette
         * @throws ValueError where `mostBytes` is below 0
         */
        public function __construct(#[SensitiveParameter] string $text, int $mostBytes = 16777216)
        {
        }

        /**
         * The exchanges it holds, in the order they were recorded.
         *
         * @return list<Exchange>
         */
        public function exchanges(): array
        {
        }

        /**
         * The text of its file, as every language writes it.
         *
         * @throws ReadError where it is longer than `MOST_BYTES`, which one read with a higher limit may be
         */
        public function written(): string
        {
        }

        /**
         * The cassette, scrubbed by `scrub`, or by what ships where it is left out.
         *
         * @throws Refused where a credential is still in it, or the rules make no redactor
         * @throws ValueError where a secret is not UTF-8
         */
        public function scrubbed(?Scrub $scrub = null): self
        {
        }
    }

    /**
     * What a cassette is scrubbed of, each part it is not told being what ships. A dump shows how
     * many secrets it is told of, and none of them.
     */
    final class Scrub
    {
        /**
         * The scrub by the redactor's rules, `keys` and `shapes`, each what ships where it is left
         * out.
         *
         * @param array<Shape>|null $shapes
         * @throws TypeError where a shape is no Shape
         */
        public function __construct(?Keys $keys = null, ?array $shapes = null)
        {
        }

        /** The same scrub, told of `secret` beside those a request carried. */
        public function knowing(Secret $secret): self
        {
        }

        /**
         * The same scrub, writing `text` wherever `secret` is: an account or a name that is not to
         * be written.
         */
        public function replacing(Secret $secret, string $text): self
        {
        }

        /**
         * The same scrub, renumbering each id of `fewest` to `most` digits from `first` on.
         *
         * @throws ValueError where one of them is below 0
         */
        public function renumbering(int $fewest, int $most, int $first): self
        {
        }

        /** The same scrub, keeping the response header `name` beside those it keeps. */
        public function keeping(string $name): self
        {
        }

        /**
         * The same scrub, keeping the value of the header `name` as it is, though its name says it
         * carries a credential: a webhook's signature a replay checks.
         */
        public function showing(string $name): self
        {
        }

        /**
         * The same scrub, leaving out a body longer than `bytes`.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function atMost(int $bytes): self
        {
        }

        /**
         * What a dump shows of it.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * When a request is the one that was recorded: always by its method, its URL and its body, and
     * beside them by what this says.
     */
    final class Matching
    {
        /**
         * The templates two paths are the same for, as each is written.
         *
         * @var list<string>
         */
        public readonly array $paths;

        /**
         * The keys the query is compared by, or null for all of it.
         *
         * @var list<string>|null
         */
        public readonly ?array $query;

        /**
         * The headers that are compared.
         *
         * @var list<string>
         */
        public readonly array $headers;

        /**
         * By `paths`, templates such as `/notes/{id}` that two paths are the same for; by `query`,
         * the keys the query is compared by, or all of it where it is left out; and by `headers`,
         * the names of those that are compared.
         *
         * @param array<PathTemplate>|null $paths
         * @param list<string>|null $query
         * @param list<string>|null $headers
         * @throws TypeError where a path is no PathTemplate
         */
        public function __construct(?array $paths = null, ?array $query = null, ?array $headers = null)
        {
        }
    }

    /**
     * A cassette played back: each request is answered with what was recorded for the request it
     * matches. Each exchange answers once and has to be asked for, unless it is told otherwise.
     */
    final class Replay
    {
        /**
         * A replay of `cassette` by `matching`. With `repeating`, the last exchange that matches
         * answers again and none has to be asked for; with `inOrder`, requests come in the order they
         * were recorded in; and with `straysAnswered`, a request the cassette holds no answer to
         * passes at {@see Replay::finish()}.
         */
        public function __construct(
            Cassette $cassette,
            ?Matching $matching = null,
            bool $repeating = false,
            bool $inOrder = false,
            bool $straysAnswered = false,
        ) {
        }

        /**
         * What `request` was answered with when it was recorded.
         *
         * @throws HttpError {@see UnansweredKind::Refused} where the cassette holds no answer to it,
         *                   the way it was recorded as unanswered, or as every client refuses a
         *                   request it cannot send
         */
        public function send(Request $request): Response
        {
        }

        /**
         * Ends the replay, where every request was one the cassette holds and every exchange that had
         * to be asked for was.
         *
         * @throws Strayed where not, naming each
         */
        public function finish(): void
        {
        }
    }

    /**
     * What sends each request through a client and records it with its answer. It holds what it
     * recorded, and hands it over scrubbed, by {@see Recorder::cassette()} alone.
     */
    final class Recorder
    {
        /**
         * A recorder that sends through `client`, which answers a {@see Response}, whose body is null
         * where it was longer than it keeps, and throws an {@see HttpError} where a request goes
         * unanswered, which is recorded; whatever else it throws leaves the request out.
         *
         * What was recorded is scrubbed by `scrub`. With `timing` how long each answer took is kept,
         * and with `naming` the name of each secret in a URL or a header is written, so a replay
         * tells one token from another. It is told the time by `clock`, or by PHP's own where it is
         * left out.
         *
         * @param callable(Request): Response $client
         * @throws TypeError where `client` is no callable or `clock` no clock
         * @throws ValueError where a secret `scrub` is told of is not UTF-8
         */
        public function __construct(
            callable $client,
            ?Scrub $scrub = null,
            bool $timing = false,
            bool $naming = false,
            Clock|ClockInterface|null $clock = null,
        ) {
        }

        /**
         * Sends `request` through the client and records it with its answer, which it answers, read
         * within as much of its body as the request asked to read.
         *
         * @throws HttpError what the client throws, or that of a request no client sends, which is
         *                   neither sent nor recorded
         * @throws TypeError where the client answers no Response
         */
        public function send(Request $request): Response
        {
        }

        /**
         * What was recorded, scrubbed: what a test writes to its file with
         * {@see Cassette::written()}.
         *
         * @throws Refused where a credential is still in it, naming the places it is at
         */
        public function cassette(): Cassette
        {
        }
    }
}
