<?php

// The classes ext-lunarlight registers for `egress-tokio`, the WebSocket it opens through the
// egress policy, as PHP declares them, for an analysis and for an editor, under
// `Lunarlight\Egress\`. A plain value is a `readonly` property, which the extension serves by a
// getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Egress {
    use Lunarlight\Http\HttpError;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use Lunarlight\Socket\Handshake;
    use Lunarlight\Socket\Received;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** Why no socket can be opened under a policy. */
    enum BuildKind: string
    {
        /** The policy leaves names unchecked, which is for a host that cannot check them. This one can. */
        case Unchecked = 'unchecked';

        /**
         * The policy names a proxy and keeps connections out of internal addresses where the proxy
         * would be asked for a name.
         */
        case Proxied = 'proxied';

        /**
         * The proxy cannot be read, is not one a socket speaks to, or would be told who asks in the
         * clear where the policy sends no credential so.
         */
        case Proxy = 'proxy';

        /** The certificate authorities the policy adds cannot be read. */
        case Roots = 'roots';

        /** The certificate the policy shows, or its key, cannot be read. */
        case Identity = 'identity';

        /** The client cannot be set up as the policy asks. */
        case Unmade = 'unmade';
    }

    /**
     * A policy no socket can be opened under: why, in the same words for every native client, and
     * nothing of a proxy's URL or a key. Only the extension makes one.
     */
    final class BuildError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly BuildKind $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): BuildKind
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This refusal, explained as the problem `code`. */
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
     * A WebSocket opened through the egress policy: text and binary messages both ways, pings, and a
     * close with a code. Every call blocks until it is done. Opening is held to the policy's
     * `connect`, once over the lookup of its name and all that follows, and a send, a ping and a
     * close to its `idle`; a receive waits for as long as its caller says. A ping from the other
     * side is answered by the socket itself and received as `heard`. A message received is behind
     * `data()`, and a dump shows the URL withheld. A socket is used in the process that opened it.
     * Only the extension makes one.
     */
    final class WebSocket
    {
        private function __construct()
        {
        }

        /**
         * A socket opened as `handshake` says, held to `policy`, or to the standard policy where none
         * is given: the internet alone, directly, an internal address refused.
         *
         * @throws BuildError where no socket can be opened under the policy
         * @throws HttpError where the policy refuses where the URL leads, or the socket could not
         *                   be opened in time or was not accepted
         */
        public static function open(Handshake $handshake, ?Policy $policy = null): self
        {
        }

        /**
         * Sends `text` as a text message, each secret in it as its value.
         *
         * @throws TypeError where `text` is neither a text, a `Secret` nor a `SecretText`
         * @throws HttpError where the socket is closed, broke off, or took longer than the policy's
         *                   `idle`
         */
        public function send(#[SensitiveParameter] string|Secret|SecretText $text): void
        {
        }

        /**
         * Sends `bytes` as a binary message.
         *
         * @throws HttpError where the socket is closed, broke off, or took longer than the policy's
         *                   `idle`
         */
        public function sendBinary(#[SensitiveParameter] string $bytes): void
        {
        }

        /**
         * Sends a ping, and answers whether it could. The pong that answers it is received as
         * `heard`.
         *
         * @throws HttpError where the socket is closed, broke off, or took longer than the policy's
         *                   `idle`
         */
        public function ping(): bool
        {
        }

        /**
         * What arrived next, waiting at most `milliseconds`, or the policy's `idle` where it is left
         * out; `null` where nothing arrived in that time, or as soon as PHP is asked to interrupt the
         * script, as its time limit and a signal's handler ask it, which it looks for every 100
         * milliseconds. A receive given up on loses nothing, and the socket stays open.
         *
         * @throws ValueError where `milliseconds` is below 0
         * @throws HttpError where the socket broke off without a close
         */
        public function receive(?int $milliseconds = null): ?Received
        {
        }

        /**
         * Closes it with `code`, 1000 where all is done, or one the protocol gives a meaning of its
         * own; a code a close may not carry is sent as none. Nothing is said of how that went, and
         * nothing waits past the policy's `idle`.
         */
        public function close(int $code = 1000): void
        {
        }

        /**
         * What a dump shows: its URL withheld, and how long a send may wait in milliseconds.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }
}
