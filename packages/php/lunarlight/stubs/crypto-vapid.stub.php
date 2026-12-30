<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: the token an application server signs to name itself to
// a push service (RFC 8292), its key, its contact and its claims. The stubs of `crypto` are a file
// for each part of it, `crypto-<part>.stub.php`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use DateTimeInterface;
    use InvalidArgumentException;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * A VAPID key: a private key on P-256, and its public half as the application server key a browser
     * subscribes with. A dump shows the public half and the private half's redaction, it has no
     * string, and it cannot be serialised.
     */
    final class VapidKey
    {
        private function __construct()
        {
        }

        /**
         * The VAPID key of `key`, which carries its public point.
         *
         * @throws VapidError of `curve` where it is not on P-256, and of `unpaired` where it carries no point
         */
        public static function of(#[SensitiveParameter] PrivateKey $key): self
        {
        }

        /**
         * The VAPID key of `point`, the uncompressed public point, and `scalar`, the secret whose text is
         * the private value, each in base64url as a Web Push library writes them, named after the secret.
         *
         * @throws KeyError where either is not base64url or the two are no key on P-256
         */
        public static function fromBase64url(string $point, #[SensitiveParameter] Secret $scalar): self
        {
        }

        public function private(): PrivateKey
        {
        }

        public function public(): PublicKey
        {
        }

        /** The public half as a browser subscribes with it: its uncompressed point in base64url. */
        public function applicationServerKey(): string
        {
        }

        /**
         * What a dump shows of it: its public half, and the private half's redaction.
         *
         * @return array{public: string, private: string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Whom the push service reaches about the application server: a `mailto:` or an `https:` address. */
    final class Subject
    {
        private function __construct()
        {
        }

        /**
         * The contact `text`.
         *
         * @throws VapidError of `subject` where it is neither, or longer than {@see Vapid::MOST_SUBJECT_BYTES}
         */
        public static function of(string $text): self
        {
        }

        public function text(): string
        {
        }
    }

    /** What a token says: the push service's origin it is for, when it expires, and the contact. */
    final class VapidClaims
    {
        private function __construct()
        {
        }

        /**
         * The claims of a token for `audience`, the push service's origin, reaching `subject`, made at
         * `now` or at this moment, and good for `lifetime` seconds, or {@see Vapid::LIFETIME}.
         *
         * The audience is an origin, and the lifetime at least a second and at most
         * {@see Vapid::MOST_LIFETIME}.
         *
         * @throws VapidError of `audience` or `lifetime` where either is not
         * @throws TypeError where `now` is no date
         */
        public static function of(
            string $audience,
            Subject $subject,
            ?DateTimeInterface $now = null,
            ?int $lifetime = null,
        ): self {
        }

        public function audience(): string
        {
        }

        /** When the token expires, in seconds since the Unix epoch. */
        public function expires(): int
        {
        }

        public function subject(): Subject
        {
        }
    }

    /** The token an application server signs, and the `Authorization` value that carries it. */
    final class Vapid
    {
        /** The seconds a token is good for unless the caller says otherwise. */
        public const int LIFETIME = 43200;

        /** The most seconds a token is good for. */
        public const int MOST_LIFETIME = 86400;

        /** The most bytes of a contact. */
        public const int MOST_SUBJECT_BYTES = 512;

        /** The most bytes of a push service's origin. */
        public const int MOST_AUDIENCE_BYTES = 512;

        /** The header of every token, as it is signed. */
        public const string HEADER = '{"typ":"JWT","alg":"ES256"}';

        private function __construct()
        {
        }

        /**
         * The token `claims` make, signed by `key` under ES256: a bearer's credential, so a Secret.
         * ECDSA's nonce is drawn, so each token is checked rather than compared.
         *
         * @throws CryptoError of `refused` where the key's public half is not its own
         */
        public static function token(#[SensitiveParameter] VapidKey $key, VapidClaims $claims): Secret
        {
        }

        /**
         * The `Authorization` value of `token` and `key`: `vapid t=`, the token, `, k=` and the
         * application server key, the token a secret of the text.
         *
         * @throws ValueError where the token is not UTF-8
         */
        public static function authorization(
            #[SensitiveParameter]
            Secret $token,
            #[SensitiveParameter]
            VapidKey $key,
        ): SecretText {
        }
    }

    /** Why a key, a contact or a claim is not one a token is signed with. */
    enum VapidReason: string
    {
        /** The key is not on P-256, the one curve ES256 signs on. */
        case Curve = 'curve';

        /** The key carries no public half beside its private value. */
        case Unpaired = 'unpaired';

        /** The contact is not a `mailto:` or an `https:` address. */
        case Subject = 'subject';

        /** The push service is not named by an origin. */
        case Audience = 'audience';

        /** The token would be good for less than a second, or too long. */
        case Lifetime = 'lifetime';
    }

    /**
     * A key, a contact or a claim that is not one a token is signed with: why. It names what is wrong
     * and never the value. Only the extension makes one. Where the extension carries `problem`, it
     * explains itself as the problem its caller sees.
     */
    final class VapidError extends InvalidArgumentException implements Explain, Refusal
    {
        /** Why it is not one a token is signed with. */
        public readonly VapidReason $reason;

        private function __construct()
        {
        }

        public function reason(): VapidReason
        {
        }

        /** Why, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This refusal, explained as the problem `code`, with its message as the detail. */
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
}
