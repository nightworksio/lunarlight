<?php

// The classes ext-lunarlight registers for `gateway`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Gateway\`: why a session refused or stopped, why it lost a
// connection, and how much of a frame it reads. Discord's sessions are in
// `gateway-discord.stub.php` and Slack's in `gateway-slack.stub.php`. A plain value is a `readonly`
// property, which the extension serves by a getter, and what holds a credential is a method. It is
// never loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds each
// class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Gateway {
    use Lunarlight\Http\HttpError;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use ValueError;

    /** Why a frame was not read, a frame not sent, or a session stopped, by the name each has in every language. */
    enum Reason: string
    {
        /** The frame is not JSON. */
        case Unreadable = 'unreadable';

        /** The frame is longer than the session reads. */
        case TooLarge = 'too_large';

        /** The frame nests deeper than the session reads. */
        case TooDeep = 'too_deep';

        /** The frame names a member twice, which two readers could each read as another. */
        case Repeated = 'repeated';

        /** The frame is not written as the platform writes one. */
        case Malformed = 'malformed';

        /** The platform closed the connection with a code reconnecting cannot help, as `$closeCode` says. */
        case Closed = 'closed';

        /** Socket Mode is turned off for the app. */
        case Disabled = 'disabled';

        /** The platform refused the token or the request for a connection, as `$status` and `$said` say. */
        case Refused = 'refused';

        /** The request for a connection may not reach its host. */
        case Unreachable = 'unreachable';

        /** The platform named an address outside the domains the session may connect to. */
        case Outside = 'outside';

        /** A URL is not a `wss` address with a host and no login. */
        case BadUrl = 'bad_url';

        /** The token was refused. */
        case BadToken = 'bad_token';

        /** The `User-Agent` is empty, or holds a byte its header cannot carry. */
        case BadAgent = 'bad_agent';

        /** There is no connection ready to send on. */
        case NotReady = 'not_ready';

        /** What was to be sent is not JSON. */
        case BadPayload = 'bad_payload';

        /** What was to be sent is longer than the platform takes. */
        case Oversized = 'oversized';

        /** The session sends that itself. */
        case Reserved = 'reserved';

        /** Sending more now would pass the platform's rate limit, for as long as `$retryAfter` says. */
        case Limited = 'limited';
    }

    /**
     * Why a frame was not read, a frame not sent, or a session stopped: its reason, with the byte of
     * the frame, the close code, the status, the error code or the wait each is part of. It holds
     * numbers, and of what a platform said only an error code that is a short word: it never holds a
     * frame or a token, so any of it may be printed.
     */
    final class GatewayError extends RuntimeException implements Explain, Refusal
    {
        /** What went wrong. */
        public readonly Reason $reason;

        /** The byte of the frame where it is wrong, where a frame was read. */
        public readonly ?int $offset;

        /** The close code the platform ended the connection with, where that is the reason. */
        public readonly ?int $closeCode;

        /** The status the platform answered with, where it refused. */
        public readonly ?int $status;

        /** The error code the platform named a refusal by, where it is a short word. */
        public readonly ?string $said;

        /**
         * How many milliseconds until the rate limit lets one more through, rounded up, so a caller
         * that waits as long is let through.
         */
        public readonly ?int $retryAfter;

        private function __construct()
        {
        }

        /** What went wrong. */
        public function reason(): Reason
        {
        }

        /** What went wrong, in `snake_case`, the same in every language. */
        public function kind(): string
        {
        }

        /** This error, explained, as the problem `code`. */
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
     * Why a session lost a connection, or did not have the one it asked for, by the name each has in
     * every language.
     */
    enum LostKind: string
    {
        /** The socket could not be opened: a driver that opens it says so. */
        case Unopened = 'unopened';

        /** The socket broke off: a driver that holds it says so. */
        case BrokeOff = 'broke_off';

        /**
         * The connection ended, with the close code `$code` where it had one. A session is told only
         * that a connection ended, so it says this for a socket that could not be opened or broke off
         * too.
         */
        case Closed = 'closed';

        /** The socket said nothing, and nothing either once it was pinged. */
        case Silent = 'silent';

        /** The platform did not greet the connection in time. */
        case Ungreeted = 'ungreeted';

        /** Discord did not acknowledge a beat before the next was due. */
        case Unacknowledged = 'unacknowledged';

        /** The platform asked the session to connect again: Discord's opcode 7, or Slack's `disconnect`. */
        case Asked = 'asked';

        /** Discord said the session is invalid, its opcode 9. */
        case Invalid = 'invalid';

        /** The request for a Slack connection went unanswered, as `$unanswered` says. */
        case Unanswered = 'unanswered';

        /**
         * Slack answered the request for a connection with no address, with `$status`, and the error
         * code `$said` where it named one as a short word.
         */
        case Unaddressed = 'unaddressed';
    }

    /**
     * Why a session lost a connection, or did not have the one it asked for, and waits before it
     * connects again: a session that only waits says nothing a person can act on. It shows nothing
     * that reads as a credential: an `HttpError` holds its URL without its query, and Slack's error
     * code is a short word.
     */
    final class Lost
    {
        /** Why. */
        public readonly LostKind $kind;

        /** The close code the connection ended with, where it ended with one. */
        public readonly ?int $code;

        /** The status Slack answered the request for a connection with, where it named no address. */
        public readonly ?int $status;

        /** The error code Slack named, where it named no address and named one as a short word. */
        public readonly ?string $said;

        /** What the socket or the request came to, where that was the cause. */
        public readonly ?HttpError $unanswered;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }
    }

    /**
     * The most a session reads of one frame it receives: 4 MiB, nested 128 deep, unless the limits
     * say otherwise. A caller that holds a connection to a larger guild than most raises them. Each
     * setting answers new limits.
     */
    final class Limits
    {
        /** The most bytes of a frame that are read unless the limits say otherwise. */
        public const int MOST_BYTES = 4194304;

        /** How deep a frame is read unless the limits say otherwise. */
        public const int MOST_DEPTH = 128;

        /** The session's own limits, each its `MOST_` constant. */
        public function __construct()
        {
        }

        /** @throws ValueError where `bytes` is below 0 */
        public function bytes(int $bytes): Limits
        {
        }

        /** @throws ValueError where `depth` is below 0 */
        public function depth(int $depth): Limits
        {
        }

        public function mostBytes(): int
        {
        }

        public function mostDepth(): int
        {
        }
    }
}
