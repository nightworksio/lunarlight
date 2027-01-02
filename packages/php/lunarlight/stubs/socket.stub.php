<?php

// The classes ext-lunarlight registers for `socket`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Socket\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Socket {
    use InvalidArgumentException;
    use Lunarlight\Http\Headers;
    use Lunarlight\Ip\Address;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Misdirected;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** Why what the other side sent cannot be read, which ends the socket. */
    enum FrameFault: string
    {
        /** A frame RFC 6455 does not allow, closed with `1002`. */
        case Protocol = 'protocol';

        /** A text message, or a close's reason, that is not UTF-8, closed with `1007`. */
        case NotText = 'not_text';

        /** A message longer than the socket takes, closed with `1009` before it is held whole. */
        case TooLong = 'too_long';
    }

    /**
     * What the other side sent that cannot be read: why, and the code the socket is closed with. It
     * holds nothing of what was sent, so it may be printed. Only the extension makes one. Where the
     * extension carries `problem`, it explains itself as the problem its reader sees.
     */
    final class FrameError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly FrameFault $reason;

        /** The code the socket is closed with: `1002`, `1007` or `1009`. */
        public readonly int $closeCode;

        /** What RFC 6455 does not allow of the frame, for {@see FrameFault::Protocol} alone. */
        public readonly ?string $why;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): FrameFault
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

    /** Why a URL is no WebSocket's that a socket can be opened to. */
    enum NotASocketKind: string
    {
        /** Its scheme is neither `ws` nor `wss`, or `//` does not follow it. */
        case Scheme = 'scheme';

        /** It names a user. A credential goes in a header. */
        case User = 'user';

        /** It has no host, or its host's brackets are not closed. */
        case Host = 'host';

        /** Its port is not decimal digits, or is past 65535. */
        case Port = 'port';

        /** Its path or query holds what cannot be sent as it is written. */
        case Target = 'target';
    }

    /**
     * A URL no WebSocket can be opened to: what is wrong, and never what the URL says, as it may
     * carry a ticket, or a user and a password. Only the extension makes one.
     */
    final class NotASocket extends InvalidArgumentException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly NotASocketKind $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): NotASocketKind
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

    /** What a dial was given that no connection can be made to. */
    enum NotADialKind: string
    {
        /** The host is neither an address written as one is nor a host name. */
        case Host = 'host';

        /** Port 0, which nothing listens on. */
        case Port = 'port';
    }

    /**
     * What a dial was given that no connection can be made to. It says why a host is none, as a
     * host name's refusal says it, and holds nothing of the host. Only the extension makes one.
     */
    final class NotADial extends InvalidArgumentException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly NotADialKind $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): NotADialKind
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

    /** What a frame is: a message, whole, or a control frame. */
    enum Opcode: string
    {
        /** A text message. */
        case Text = 'text';

        /** A binary message. */
        case Binary = 'binary';

        /** A close, with its code where it has one. */
        case Close = 'close';

        /** A ping, which the other side answers with a pong. */
        case Ping = 'ping';

        /** A pong, the answer to a ping. */
        case Pong = 'pong';
    }

    /**
     * What arrived whole: a message, its fragments joined, or a control frame. A message may carry
     * another service's token, so what it carried is behind `data()`, and a dump shows its length
     * alone. Only the extension makes one.
     */
    final class Arrived
    {
        /** What it is. */
        public readonly Opcode $kind;

        /** The code a close carried, or `null` where it carried none or it is no close. */
        public readonly ?int $code;

        /** How many bytes it carried. */
        public readonly int $length;

        private function __construct()
        {
        }

        /**
         * What it carried: a text message's UTF-8, a binary message's bytes or a ping's payload, and
         * nothing for a pong or a close.
         */
        public function data(): string
        {
        }

        /**
         * What a dump shows: its kind, its length and a close's code.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * The frames the other side sends, read from the bytes received in whatever chunks they arrive:
     * a server's, which a client reads, or a client's, each masked, which a server reads. It takes
     * what its side may, a message no longer than its bound, and text checked for UTF-8 as its bytes
     * arrive. Any split of the same bytes gives the same arrivals and the same fault. After a close,
     * or a fault, nothing more is read.
     */
    final class Frames
    {
        /** Whether a close or a fault ended the socket, so nothing more is read. */
        public readonly bool $over;

        /**
         * The frames a server sends, which a client reads, taking messages of up to `most` bytes,
         * {@see Handshake::MESSAGE} where it is left out.
         *
         * @throws ValueError where `most` is below 0
         */
        public function __construct(?int $most = null)
        {
        }

        /**
         * The frames a client sends, each masked, which a server reads, taking messages of up to
         * `most` bytes.
         *
         * @throws ValueError where `most` is below 0
         */
        public static function fromClient(?int $most = null): self
        {
        }

        /**
         * Reads `bytes`, the next received, and answers what each completes, in order.
         *
         * @return list<Arrived>
         *
         * @throws FrameError where they cannot be read: what arrived before the fault is handed by
         *                    `beforeFault()`, and nothing after it is read
         */
        public function feed(#[SensitiveParameter] string $bytes): array
        {
        }

        /**
         * What the chunk last refused completed before its fault; each is handed once, and none
         * where no chunk was refused.
         *
         * @return list<Arrived>
         */
        public function beforeFault(): array
        {
        }
    }

    /**
     * One whole frame, as a client or a server writes it. A client masks every frame it sends with
     * a key drawn afresh for it, and a server masks none (RFC 6455 §5.1). A control frame carries at
     * most {@see Frame::MOST_CONTROL_BYTES} bytes, so one longer is written as nothing.
     */
    final class Frame
    {
        /** The most bytes of a control frame's payload: a close, a ping and a pong carry no more. */
        public const int MOST_CONTROL_BYTES = 125;

        private function __construct()
        {
        }

        /**
         * `payload` as one whole frame a client sends, masked with `key`, four bytes drawn for it
         * alone, as `random_bytes(4)` draws them; or `null` for a control frame over
         * {@see Frame::MOST_CONTROL_BYTES} bytes.
         *
         * @throws ValueError where `key` is not four bytes
         */
        public static function masked(
            Opcode $opcode,
            #[SensitiveParameter]
            string $payload,
            string $key,
        ): ?string {
        }

        /**
         * `payload` as one whole frame a server sends, which it masks with no key; or `null` for a
         * control frame over {@see Frame::MOST_CONTROL_BYTES} bytes.
         */
        public static function unmasked(Opcode $opcode, #[SensitiveParameter] string $payload): ?string
        {
        }
    }

    /** The codes a close carries, as RFC 6455 and IANA's registry number them. */
    final class Close
    {
        private function __construct()
        {
        }

        /**
         * Whether `code` is one a close may carry: one the protocol or IANA's registry gives a
         * meaning, or one kept for libraries (3000 to 3999) or for applications (4000 to 4999).
         * `1005`, `1006` and `1015` say what happened to a connection and are never sent.
         */
        public static function sendable(int $code): bool
        {
        }

        /**
         * The payload of a close that carries `code`: its two bytes where it is sendable, and
         * nothing otherwise.
         */
        public static function payload(int $code): string
        {
        }
    }

    /**
     * Where a WebSocket's URL leads: whether it is secured, the host and port a dial takes, the
     * authority the `Host` header writes, and the path and query asked for. The path and query may
     * hold a ticket, so they are behind `target()`, and a dump shows where it leads alone. Only the
     * extension makes one.
     */
    final class Place
    {
        /** Whether the socket is secured with TLS from its first byte. */
        public readonly bool $secured;

        /** The host, as a dial takes it: an IPv6 address without its brackets. */
        public readonly string $host;

        /** The port: the URL's, or 443 for `wss:` and 80 for `ws:`. */
        public readonly int $port;

        /** The host and the port as the URL writes them, which is what the `Host` header carries. */
        public readonly string $authority;

        private function __construct()
        {
        }

        /** The path and the query asked for, from the `/` that begins them, without the fragment. */
        public function target(): string
        {
        }

        /**
         * What a dump shows: whether it is secured, its host and its port.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * How a WebSocket is opened: where, with which headers and sub-protocols, and how long a message
     * it reads. Each step answers a new handshake. Its URL and its headers' values are held as
     * `SecretText`, and a dump shows the URL withheld and the headers by their names. A socket to a
     * `ws:` URL is never secured, so it sends no secret in its handshake unless the handshake allows
     * cleartext.
     */
    final class Handshake
    {
        /** The most bytes of one message read where nothing says otherwise, 16 MiB. */
        public const int MESSAGE = 16777216;

        /**
         * The sub-protocols it offers, in the order they are preferred.
         *
         * @var list<string>
         */
        public readonly array $protocols;

        /** The most bytes of one message it reads. */
        public readonly int $most;

        /** Whether it may send a secret before the socket is secured. */
        public readonly bool $cleartext;

        /**
         * A handshake to `url`, with no headers or sub-protocols, reading messages of up to
         * {@see Handshake::MESSAGE} bytes.
         *
         * @throws TypeError where `url` is neither a text, a `Secret` nor a `SecretText`
         */
        public function __construct(#[SensitiveParameter] string|Secret|SecretText $url)
        {
        }

        /**
         * The same handshake, which also sends the header `name` with `value`, a text held as a
         * secret but where the header is known to carry none. One that cannot be written as one
         * header is held all the same, and `unsendable()` says why it is not sent.
         *
         * @throws TypeError where `value` is neither a text, a `Secret` nor a `SecretText`
         */
        public function header(string $name, #[SensitiveParameter] string|Secret|SecretText $value): self
        {
        }

        /** The same handshake, which also offers the sub-protocol `name`, after any it offers already. */
        public function protocol(string $name): self
        {
        }

        /**
         * The same handshake, reading no message longer than `most` bytes; a longer one closes the
         * socket with `1009`.
         *
         * @throws ValueError where `most` is below 0
         */
        public function atMost(int $most): self
        {
        }

        /** The same handshake, which may send a secret over a socket that is not secured. */
        public function cleartextAllowed(): self
        {
        }

        /** Its URL. */
        public function url(): SecretText
        {
        }

        /** The headers it sends beside the protocol's own, in order. */
        public function headers(): Headers
        {
        }

        /**
         * Where its URL leads, read as every reader reads it.
         *
         * @throws NotASocket where no socket is opened to the URL
         */
        public function place(): Place
        {
        }

        /**
         * The `http:` or `https:` URL the socket shares a host and a port with, its secrets where
         * they were.
         *
         * @throws NotASocket where no socket is opened to the URL
         */
        public function web(): SecretText
        {
        }

        /**
         * The same handshake, to the socket URL the web URL `web` spells, as a policy that judged
         * the web URL hands it back.
         *
         * @throws NotASocket where `web` spells no socket URL
         * @throws TypeError where `web` is neither a text, a `Secret` nor a `SecretText`
         */
        public function atWeb(#[SensitiveParameter] string|Secret|SecretText $web): self
        {
        }

        /** Whether the socket is secured: whether its URL is a `wss:` one. */
        public function secured(): bool
        {
        }

        /** Whether its URL or a header's value holds a secret. */
        public function holdsSecret(): bool
        {
        }

        /** Whether it would send a secret over a socket that is not secured. */
        public function exposesSecret(): bool
        {
        }

        /**
         * The bound secret it would take where it may not go, in its URL or in a header's value,
         * and the host, or `null` where each may go to the host its URL names. A `wss:` socket is
         * judged as an `https:` request is and a `ws:` one as plain `http`, whatever the handshake
         * allows.
         */
        public function misdirected(): ?Misdirected
        {
        }

        /**
         * Why it cannot be sent, or `null` where it can: a sub-protocol or a header's name that is
         * no token, a header's value that is no field-value, a header the protocol writes itself, a
         * secret bound to other hosts than its URL's, or a secret over a socket that is not secured.
         */
        public function unsendable(): ?string
        {
        }

        /**
         * Why a server's answer that chose the sub-protocols `chosen` is refused, or `null` where it
         * is taken.
         *
         * @param list<string> $chosen
         *
         * @throws TypeError where a member of `chosen` is no text
         */
        public function unchosen(array $chosen): ?string
        {
        }

        /**
         * What a dump shows: its URL withheld, the names of its headers, its sub-protocols, its
         * bound and whether it allows cleartext.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * Where a connection goes, and how it is secured as it opens: with TLS from its first byte, or
     * plain. Either way the certificate is checked for the host named here, and a plain connection
     * writes no secret until it is secured unless the dial allows cleartext. It is a value: nothing
     * here connects.
     */
    final class Dial
    {
        /** The host, as a name is written or as an address is: IPv6 without its brackets. */
        public readonly string $host;

        /** The address the host is written as, or `null` where it is a name. */
        public readonly ?Address $address;

        /**
         * The addresses the connection is held to, as a policy judged them, or `null` where it is
         * held to none.
         *
         * @var list<Address>|null
         */
        public readonly ?array $addresses;

        /** The port, never 0. */
        public readonly int $port;

        /** Whether the connection is secured with TLS from its first byte. */
        public readonly bool $opensSecured;

        /** Whether a secret may be written over it before it is secured. */
        public readonly bool $allowsCleartext;

        private function __construct()
        {
        }

        /**
         * A connection to `host` on `port`, secured with TLS from its first byte. `host` is a host
         * name as DNS writes it, or an address written as one is: four decimal numbers, or IPv6 text
         * with or without its brackets; `127.1` is neither.
         *
         * @throws NotADial where `host` is neither, or `port` is 0
         * @throws ValueError where `port` is not from 0 to 65535
         */
        public static function tls(string $host, int $port): self
        {
        }

        /**
         * A connection to `host` on `port` that opens plain, and may be turned to TLS in place by
         * its protocol.
         *
         * @throws NotADial where `host` is neither, or `port` is 0
         * @throws ValueError where `port` is not from 0 to 65535
         */
        public static function plain(string $host, int $port): self
        {
        }

        /** The same dial, which may write a secret over the connection before it is secured. */
        public function cleartextAllowed(): self
        {
        }

        /**
         * The same dial, whose protocol writes `secret` once it is open, after any it writes
         * already. It keeps the secret's name and the hosts it is bound to, and never its value.
         */
        public function writing(Secret $secret): self
        {
        }

        /**
         * The first secret it is `writing()` that may not go where it leads, and the host, or `null`
         * where each may. A connection that opens plain writes its secrets once it is secured,
         * unless the dial allows cleartext. A protocol that writes one before TLS starts, over a
         * dial that does not say so, is not caught here: refusing every plain dial would refuse
         * `STARTTLS` with it.
         */
        public function misdirects(): ?Misdirected
        {
        }

        /**
         * Why `secret` may not be written to this connection, or `null` where it may: a secret
         * bound to hosts goes to the dial's host where it is one of them, and only once the
         * connection is `secured`, unless its binding takes a plain one. A protocol asks before it
         * writes a secret, and says whether TLS is on by then.
         */
        public function misdirected(Secret $secret, bool $secured): ?Misdirected
        {
        }

        /**
         * The same dial, held to `addresses`: the only ones the connection may be made to, which a
         * policy judges in place of looking the host up.
         *
         * @param list<Address> $addresses
         *
         * @throws TypeError where an entry is no address
         */
        public function heldTo(array $addresses): self
        {
        }

        /** Where it goes, as an error names it: the host and the port, an IPv6 address in brackets. */
        public function place(): string
        {
        }
    }

    /** What a WebSocket received. */
    enum ReceivedKind: string
    {
        /** A text message, whole. */
        case Text = 'text';

        /** A binary message, whole. */
        case Binary = 'binary';

        /** A ping or a pong: the other side is there. A ping is answered by the socket itself. */
        case Heard = 'heard';

        /** The socket was closed. Nothing more is received. */
        case Closed = 'closed';
    }

    /**
     * What a WebSocket received next: a message, whole, a sign that the other side is there, or the
     * close that ends it. A message may carry another service's token, so what it carried is behind
     * `data()`, and a dump shows its length alone. Only the extension makes one, as
     * `Lunarlight\Egress\WebSocket` receives it.
     */
    final class Received
    {
        /** What it is. */
        public readonly ReceivedKind $kind;

        /** The code the close carried, or `null` where it carried none or it is no close. */
        public readonly ?int $code;

        /** How many bytes the message carried, and 0 where it is none. */
        public readonly int $length;

        private function __construct()
        {
        }

        /** What the message carried: a text's UTF-8 or a binary message's bytes, and nothing where it is no message. */
        public function data(): string
        {
        }

        /**
         * What a dump shows: its kind, its length and a close's code.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }
}
