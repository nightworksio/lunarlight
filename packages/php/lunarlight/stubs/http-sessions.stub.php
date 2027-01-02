<?php

// The classes ext-lunarlight registers for `http`'s sessions and flows, under `Lunarlight\Http\`, as
// PHP declares them, for an analysis and for an editor: a conversation with a service an application
// writes as values, and a session held across the flows sent through it. Nothing here sends a
// request: each is handed to the application's own sender. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and method
// here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use Lunarlight\Problem;
    use Lunarlight\Secret\Bound;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * A conversation with a service, held as values: it asks for each request to be sent, reads each
     * answer, and sends nothing itself. An application implements it.
     */
    interface Flow
    {
        /** The first request to send. Asked again, it starts the conversation over. */
        public function start(): Request;

        /**
         * What follows `response`, the answer to the last request the flow asked for: another
         * request sent, or nothing more, with what it found. It throws where the service refused,
         * or answered what it cannot read.
         */
        public function answer(Response $response): Step;
    }

    /** What a flow asks for after an answer. Only the extension makes one, by `send()` or `done()`. */
    final class Step
    {
        private function __construct()
        {
        }

        /** Send `request`, and hand its answer to the flow. */
        public static function send(Request $request): Step
        {
        }

        /** The flow is done, and `found` is what it found. */
        public static function done(#[SensitiveParameter] mixed $found = null): Step
        {
        }

        /** Whether it asks for nothing more. */
        public function isDone(): bool
        {
        }

        /**
         * What a dump shows of it: whether it is done, and nothing it carries.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * A session, opened by signing in, a `POST` whose answer sets it, or handed over in a header of
     * the answer that refuses a request, and carried in cookies or in a header. A request refused
     * with the status that ends it opens it again and is sent once more. Its cookies are kept in the
     * jar it is opened over, and that jar's clock tells it the time. Only the extension makes one.
     */
    final class Session
    {
        /** The status that ends a session signed in to, unless it is told otherwise. */
        public const int SIGNED_OUT = 401;

        /** The status of the answer that hands a session over, unless it is told otherwise. */
        public const int HANDED = 409;

        private function __construct()
        {
        }

        /**
         * A session opened by sending `signIn`, whose answer sets it, over `jar`, which keeps its
         * cookies from then on; carried in cookies, or in the header `carriedIn`, which the answer
         * that signs in names it in, and ended by an answer of `refusedWith`, 401 where it is left
         * out. A token in `carriedIn` goes to the host of `signIn` alone, or to those of `hosts` where
         * it is given, for a service that answers at several.
         *
         * @throws ValueError where `jar` keeps another session's cookies or `refusedWith` is no status
         */
        public static function signingIn(
            Jar $jar,
            Request $signIn,
            ?string $carriedIn = null,
            ?int $refusedWith = null,
            ?Bound $hosts = null,
        ): Session {
        }

        /**
         * A session handed over in the header `header` of the answer that refuses a request, by the
         * status `refusedWith`, 409 where it is left out, and carried back in that header, over
         * `jar`. It is taken from, and carried to, the host that first handed it alone, or those of
         * `hosts` where it is given.
         *
         * @throws ValueError as `signingIn()`
         */
        public static function handed(
            Jar $jar,
            string $header,
            ?int $refusedWith = null,
            ?Bound $hosts = null,
        ): Session {
        }

        /** Whether it is open: signed in to or handed over, and not ended since. */
        public function isOpen(): bool
        {
        }

        /** Ends it here: its token and the cookies its sign-in set are let go of. */
        public function forget(): void
        {
        }

        /**
         * What `flow` finds, sent through the session: each request carries the session, opened
         * first where it is not, and one refused for a session that ended is sent once more after it
         * is opened again. Each request is sent by `send`, which answers a `Response` or throws where
         * nothing did, as an `HttpError`.
         *
         * @param callable(Request): Response $send
         * @throws TypeError where `send` is no callable or answers no `Response`, or `flow` answers
         *                   no `Request` or `Step`
         * @throws HttpError of `unsendable` where a request is one no client sends, which is not sent
         * @throws SessionError where the session is not opened
         */
        public function run(Flow $flow, callable $send): mixed
        {
        }

        /**
         * What a dump shows of it: how it is opened and carried, the status that ends it and
         * whether it is open.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a session is not opened. */
    enum SessionKind: string
    {
        /** The sign-in was answered with no success. */
        case Refused = 'refused';

        /** The answer that should open it carried no session. */
        case Unopened = 'unopened';
    }

    /** A session that is not opened: why, and the status of the answer that opened none. */
    final class SessionError extends RuntimeException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly SessionKind $reason;

        /** The status of the answer that opened no session. */
        public readonly int $status;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): SessionKind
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
