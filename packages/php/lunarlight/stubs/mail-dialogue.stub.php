<?php

// The classes ext-lunarlight registers for `mail` under `Lunarlight\Mail\` that speak SMTP: a
// session that does no I/O, the step it asks for next, how it signs in, and a server's replies read
// from the bytes it sends. Why a session is refused is in `mail.stub.php`. The connection is the
// caller's, and what carries a credential or a server's words is a method. It is never loaded: the
// extension defines these classes. The extension's `tests/StubTest.php` holds each class, property
// and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Mail {
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use SensitiveParameter;
    use ValueError;

    /** How a connection to a server is secured, by the name each has in every language. */
    enum Opening: string
    {
        /** TLS from the first byte, before the server greets. */
        case Tls = 'tls';

        /**
         * In the clear, upgraded in place by STARTTLS (RFC 3207), which the dialogue requires the server
         * to offer.
         */
        case StartTls = 'starttls';

        /**
         * In the clear throughout, as a relay on the local network is reached. No credential is sent over
         * it unless the dialogue is told it may be.
         */
        case Plain = 'plain';
    }

    /** A SASL mechanism a dialogue signs in by, as `AUTH` and `EHLO` name it. */
    enum Mechanism: string
    {
        /** `PLAIN` (RFC 4616), the user name and the password in the first line. */
        case Plain = 'PLAIN';

        /** `LOGIN`, the user name and the password each when the server asks. */
        case Login = 'LOGIN';

        /** `XOAUTH2`, the user name and an OAuth 2.0 access token, as Google's and Microsoft's servers take them. */
        case Xoauth2 = 'XOAUTH2';
    }

    /** What a dialogue asks for next, by the name each has in every language. */
    enum Next: string
    {
        /** Read more of what the server sends, and hand it to `receive()`. */
        case Receive = 'receive';

        /** Write `line()`, then read what the server sends and hand it to `receive()`. */
        case Send = 'send';

        /**
         * Begin TLS on the connection, in place, checking the server's certificate for its host, and
         * then call `secured()`. Nothing more is read before TLS begins.
         */
        case StartTls = 'starttls';

        /**
         * The dialogue is over: write `Dialogue::QUIT`, read its reply if it is wanted, and close the
         * connection. It ended with `$reply`, the server's last reply to what was asked, or `$error`.
         */
        case Quit = 'quit';
    }

    /**
     * How a session signs in, once the connection is secured: a mechanism, a user name, and a password
     * or a token, which no printing shows. Only its static methods make one.
     */
    final class Auth
    {
        /** The mechanism. */
        public readonly Mechanism $mechanism;

        /** The user name. */
        public readonly string $username;

        /**
         * `AUTH PLAIN` as `username` with `password` (RFC 4616).
         *
         * @throws MailError of `bad_credentials` where either holds a NUL
         * @throws ValueError where `password` is not UTF-8
         */
        public static function plain(string $username, #[SensitiveParameter] Secret $password): self
        {
        }

        /**
         * `AUTH LOGIN` as `username` with `password`.
         *
         * @throws MailError of `bad_credentials` where either is empty
         * @throws ValueError where `password` is not UTF-8
         */
        public static function login(string $username, #[SensitiveParameter] Secret $password): self
        {
        }

        /**
         * `AUTH XOAUTH2` as `username` with the access token `token`.
         *
         * @throws MailError of `bad_credentials` where either holds a `\x01`
         * @throws ValueError where `token` is not UTF-8
         */
        public static function xoauth2(string $username, #[SensitiveParameter] Secret $token): self
        {
        }
    }

    /**
     * One reply of a server: its code, its enhanced status code where its first line gives one, and its
     * lines' text. A server's words may repeat what the client said, so they leave through `lines()`
     * alone and no printing shows them.
     */
    final class Reply
    {
        /** The three-digit code, from 200 to 599. */
        public readonly int $code;

        /**
         * The enhanced status code the first line starts with, such as `5.7.8` (RFC 3463), where it
         * starts with one.
         */
        public readonly ?string $enhanced;

        /** Whether it is a transient failure (`4xx`), which may pass later. */
        public readonly bool $transient;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /**
         * The text of each line, after its code and its separator, each byte that is no UTF-8 replaced.
         *
         * @return list<string>
         */
        public function lines(): array
        {
        }

        /** The reply as an error names it: its codes alone, never its text. */
        public function named(): string
        {
        }
    }

    /**
     * The bytes a server sent, read into replies as they complete. Each reply is at most `MOST_REPLY`
     * bytes, in at most `MOST_REPLY_LINES` lines of at most `MOST_REPLY_LINE` bytes, so a server that
     * never ends a line or a reply is refused before it fills the memory.
     */
    final class Replies
    {
        /** The most bytes one reply may hold, every line's code, separator and line end counted. */
        public const int MOST_REPLY = 16384;

        /** The most bytes one line of a reply may hold, its line end aside. */
        public const int MOST_REPLY_LINE = 2048;

        /** The most lines one reply may hold. */
        public const int MOST_REPLY_LINES = 128;

        /** Nothing received yet. */
        public function __construct()
        {
        }

        /** Takes `bytes`, the next the server sent. */
        public function take(#[SensitiveParameter] string $bytes): void
        {
        }

        /** Whether it holds bytes of no whole reply yet. */
        public function pending(): bool
        {
        }

        /**
         * The next whole reply, where the bytes taken complete one, and `null` where they do not yet.
         *
         * @throws MailError of `unreadable_reply` where a line holds no code from 200 to 599, or another
         *                   code than the line before it in its reply, and of `reply_too_long` where a
         *                   line or a reply is longer than is read. After it the bytes are no replies,
         *                   and nothing more is read from them.
         */
        public function reply(): ?Reply
        {
        }
    }

    /**
     * What a dialogue asks for next, by its `$next`: `$reply` and `$error` are `null` but where it
     * ended. A line may carry a credential, so it leaves through `line()` as a `SecretText`.
     */
    final class Step
    {
        /** What to do. */
        public readonly Next $next;

        /** The server's last reply to what was asked, where the dialogue ended with what was asked done. */
        public readonly ?Reply $reply;

        /** Why the dialogue ended, where it ended refused. */
        public readonly ?MailError $error;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** The bytes to write, where the step sends: a line that signs in holds its credential as a secret. */
        public function line(): ?SecretText
        {
        }
    }

    /**
     * One SMTP session, written without input or output (RFC 5321). The server speaks first, so a
     * caller connects, reads, and hands what it read to `receive()`, and then does what each `Step`
     * says until it is `quit`. Where `receive()` throws, the server sent what is no dialogue, and the
     * caller closes the connection and says nothing more. It holds the credential it signs in with and
     * the message it sends, and shows neither. Only its static methods make one.
     */
    final class Dialogue
    {
        /** What a client says to end a session, whatever came before: the bytes a caller writes as a dialogue quits. */
        public const string QUIT = "QUIT\r\n";

        /**
         * A session greeting as `hello`, over a connection opened as `opening`, sending `message`, as
         * written, in `envelope`.
         *
         * @throws MailError of `bad_hello` where `hello` is neither a host name nor an address literal,
         *                   and why `message` cannot be sent, as `Mail::stuffed()` says
         */
        public static function sending(
            string $hello,
            Opening $opening,
            Envelope $envelope,
            #[SensitiveParameter]
            string $message,
        ): self {
        }

        /**
         * A session greeting as `hello`, over a connection opened as `opening`, that signs in, where it
         * is given an `Auth`, and ends before `MAIL FROM`, sending nothing: whether a server takes a
         * sign-in, asked without a message.
         *
         * @throws MailError of `bad_hello` where `hello` is neither a host name nor an address literal
         */
        public static function probing(string $hello, Opening $opening): self
        {
        }

        /**
         * The port a server takes `opening` on where none is named: 465 for TLS from the first byte, 587
         * for submission upgraded in place, and 25 for a plain session.
         */
        public static function port(Opening $opening): int
        {
        }

        /** The same session, signing in as `auth` says once the connection is secured. */
        public function signingIn(Auth $auth): self
        {
        }

        /**
         * The same session, sending its credential over a connection that is not secured, as a test
         * server or a relay behind the same wall is reached. Anyone on the way reads it.
         */
        public function cleartextAllowed(): self
        {
        }

        /**
         * What to do after `bytes`, the next the server sent.
         *
         * @throws MailError where the server sent what is no dialogue: `unreadable_reply`,
         *                   `reply_too_long`, `injected` where it sent more after its answer to STARTTLS
         *                   before TLS began, and `out_of_turn` where it sent more than its reply;
         *                   `unasked` where the dialogue waits for TLS or has ended. The caller closes
         *                   the connection without a word.
         */
        public function receive(#[SensitiveParameter] string $bytes): Step
        {
        }

        /**
         * What to do once TLS has begun on the connection, as a step asked: greet the server again,
         * forgetting what it offered in the clear.
         *
         * @throws MailError of `unasked` where the dialogue did not ask for TLS
         */
        public function secured(): Step
        {
        }
    }
}
