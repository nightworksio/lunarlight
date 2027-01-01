<?php

// The classes ext-lunarlight registers for `secret`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Secret\`. A plain value is a `readonly` property, which the
// extension serves by a getter; what may hold a credential is behind a method. It is never loaded:
// the extension defines these classes. The extension's `tests/StubTest.php` holds each class,
// property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Secret {
    use DateTimeImmutable;
    use DateTimeInterface;
    use JsonSerializable;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use Stringable;
    use TypeError;
    use ValueError;

    /**
     * What a class of an application's own implements that is made from a secret, such as a key
     * read from one, to be shown only as that secret: its string and its JSON are the secret's
     * redaction, and the secret leaves only through a method of the class's own.
     */
    interface HoldsSecret extends Stringable, JsonSerializable
    {
        /** The name of the secret it was read from, where it has one. */
        public function name(): ?string;

        /** How it is shown wherever its bytes would be: the redaction of the secret it was read from. */
        public function redacted(): string;
    }

    /**
     * What is wrong with a text that is no host on a list, by the name it has in every language: a
     * host name's fault, or one of the two a list of hosts adds. A last label that is a number is
     * refused as an address is.
     */
    enum HostFault: string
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

        /** It is bracketed or ends in a number, as an address does, and is not written as one is. */
        case Address = 'address';

        /** It is a host name with an A-label that writes no name UTS #46 takes, so no request reaches it. */
        case Unreached = 'unreached';
    }

    /**
     * A list of hosts one of which is no host: which one, what is wrong with it and the byte the
     * fault is at. It holds nothing of the text, which may be a URL with a credential in it. Only
     * the extension makes one.
     */
    final class BoundError extends RuntimeException implements Refusal
    {
        /** Where the host stands in the list, the first being 1. */
        public readonly int $place;

        /** What is wrong with it. */
        public readonly HostFault $reason;

        /** The byte of the host the fault is at, the first being 0. */
        public readonly int $at;

        private function __construct()
        {
        }

        /** What is wrong with it. */
        public function reason(): HostFault
        {
        }

        /** The kind of the error, in `snake_case`, the same in every language: `not_a_host`. */
        public function kind(): string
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
     * The only hosts a secret may be sent to, and whether it may go to them over plain `http`. An
     * empty list lets the secret go nowhere. It holds no value, and shows what it holds.
     */
    final class Bound
    {
        /**
         * The hosts, each once in the form it is matched in: the names in lower case without a
         * root's dot, then the addresses.
         *
         * @var list<string>
         */
        public readonly array $hosts;

        /** Whether the secret may go to its hosts over plain `http` too. */
        public readonly bool $takesPlain;

        /**
         * The binding to `hosts`, each a host name or an IP address on its own, with no scheme,
         * port, path or wildcard, over `https` alone.
         *
         * @param list<string> $hosts
         * @throws BoundError for the first that is no host
         * @throws TypeError where one is no string
         */
        public function __construct(#[SensitiveParameter] array $hosts)
        {
        }

        /**
         * The binding to `hosts`, as the constructor makes it.
         *
         * @param list<string> $hosts
         * @throws BoundError for the first that is no host
         * @throws TypeError where one is no string
         */
        public static function of(#[SensitiveParameter] array $hosts): self
        {
        }

        /** The same hosts, taking plain `http` too: for a service reached in the clear on purpose. */
        public function overPlain(): self
        {
        }

        /** The hosts both this binding and `other` hold, over plain `http` only where both take it. */
        public function narrowed(Bound $other): self
        {
        }

        /**
         * Whether a secret so bound may be sent to `host` over `https`, where `secure` says so, or
         * over plain `http`. No host is admitted where `host` is null or is no name or address.
         */
        public function admits(?string $host, bool $secure): bool
        {
        }

        /** Whether `other` holds the same hosts and takes plain `http` alike. */
        public function sameAs(Bound $other): bool
        {
        }
    }

    /**
     * A bound secret that something carries, by its name and its hosts alone: what a request keeps
     * of a secret written into its body, which is bytes. It holds no value. Only the extension
     * makes one.
     */
    final class Carried
    {
        /** The name the secret's configuration gives it, or null where it has none. */
        public readonly ?string $name;

        private function __construct()
        {
        }

        /** The hosts the secret may be sent to. */
        public function bound(): Bound
        {
        }

        /** Why the secret may not be sent to `host`, as {@see Secret::misdirected()} answers, or null. */
        public function misdirected(?string $host, bool $secure): ?Misdirected
        {
        }
    }

    /** Why a bound secret is not sent where a request would take it, by the name each has in every language. */
    enum MisdirectedKind: string
    {
        /** The URL has no host that every reader of it finds, or one that is no name or address. */
        case Hostless = 'hostless';

        /** The host is not one the secret is bound to. */
        case Unlisted = 'unlisted';

        /** The host is one the secret is bound to, and the request is plain `http`, which the binding does not take. */
        case Plain = 'plain';
    }

    /**
     * A request that would send a bound secret to a host it is not bound to, or in the clear, and
     * so is not sent. It names the secret and the host, and holds no value. Its string is the
     * refusal as a sentence. Only the extension makes one.
     */
    final class Misdirected implements Stringable
    {
        /** Why the secret is not sent. */
        public readonly MisdirectedKind $reason;

        /** The name of the secret, or null where it has none. */
        public readonly ?string $secret;

        /**
         * The host the request would have taken the secret to, in the form it is matched in, or
         * null where the URL has none that can be read.
         */
        public readonly ?string $host;

        private function __construct()
        {
        }

        /** Why the secret is not sent, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        public function __toString(): string
        {
        }
    }

    /**
     * A secret's value, with the name its configuration gives it where it has one, and when it
     * stops being good where it is issued for a time. Its string, its JSON and every dump of it
     * show its redaction, `[REDACTED]` or `[REDACTED:NAME]`; it cannot be serialised, and its value
     * leaves only through {@see Secret::expose()}. Bound to hosts, it holds a request it is
     * written into to them.
     *
     * Two secrets are never `==`, whatever they hold: a secret is equal to itself alone. Whether two
     * hold the same is asked of {@see Secret::sameAs()}, and a presented value of
     * {@see Secret::matches()}.
     */
    final class Secret implements JsonSerializable, Stringable
    {
        /** What is shown in place of a secret's value, in every language. */
        public const string REDACTED = '[REDACTED]';

        /** What every redaction opens with, named or not. */
        public const string REDACTED_PREFIX = '[REDACTED';

        /** The value a stand-in holds: one every rule a credential is held to takes, and no credential. */
        public const string STAND_IN = 'stand-in';

        /** What the configuration calls it, or null where it has no name. */
        public readonly ?string $name;

        /** When it stops being good, in UTC, or null where it was issued for no time. */
        public readonly ?DateTimeImmutable $expires;

        public function __construct(#[SensitiveParameter] string $value, ?string $name = null)
        {
        }

        /** A secret with no name. */
        public static function of(#[SensitiveParameter] string $value): self
        {
        }

        /** The secret `name`, whose value is `value`. */
        public static function named(string $name, #[SensitiveParameter] string $value): self
        {
        }

        /**
         * A stand-in for the secret `name`, for a request written and never sent, such as a dry
         * run's: its value is `STAND_IN`, and it is shown by its name, as the real secret is.
         */
        public static function standIn(string $name): self
        {
        }

        /** `[REDACTED:NAME]`, with the name as it is, or `[REDACTED]` where it is null. */
        public static function redaction(?string $name = null): string
        {
        }

        /**
         * The same secret, good until `at` and not from then on.
         *
         * @throws TypeError where `at` is outside the instants the engines read
         */
        public function withExpires(DateTimeInterface $at): self
        {
        }

        /**
         * The same secret, sent to `hosts` alone, each a host name or an IP address on its own, and
         * over `https` alone. A secret bound before goes to the hosts both lists hold.
         *
         * @param list<string> $hosts
         * @throws BoundError for the first that is no host
         * @throws TypeError where one is no string
         */
        public function onlyTo(#[SensitiveParameter] array $hosts): self
        {
        }

        /** The same secret, sent only where `bound` and a binding it has both let it go. */
        public function boundTo(Bound $bound): self
        {
        }

        /** The hosts it may be sent to, or null where it is bound to none and may go anywhere. */
        public function bound(): ?Bound
        {
        }

        /**
         * A secret holding `value`, made from this one, such as its value in base64: it has the
         * same name and goes to the same hosts, and is issued for no time.
         */
        public function derived(#[SensitiveParameter] string $value): self
        {
        }

        /** Its name and its hosts without its value, or null where it is bound to none. */
        public function carried(): ?Carried
        {
        }

        /**
         * Why it may not be sent to `host` over `https`, where `secure` says so, or over plain
         * `http`, or null where it may. `host` is null where a URL has none every reader finds.
         */
        public function misdirected(?string $host, bool $secure): ?Misdirected
        {
        }

        /**
         * Whether it is no longer good at `now`: from the instant it expires on, that instant
         * included, and never where it was issued for no time.
         *
         * @throws TypeError where `now` is outside the instants the engines read
         */
        public function expiredAt(DateTimeInterface $now): bool
        {
        }

        /** The value, for the code that sends it and nothing else. */
        public function expose(): string
        {
        }

        /** `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
        public function redacted(): string
        {
        }

        /** Whether `other` has the same name, expiry, hosts and value, the value compared in constant time. */
        public function sameAs(Secret $other): bool
        {
        }

        /**
         * Whether `$presented`, such as a token that came with a request, is the value, compared in time
         * that tells neither where they differ nor how long the value is. Name and expiry are not asked.
         */
        public function matches(#[SensitiveParameter] string $presented): bool
        {
        }

        public function __toString(): string
        {
        }

        public function jsonSerialize(): string
        {
        }
    }

    /**
     * A text that may carry secrets, such as a URL or a header value, kept as its pieces: its
     * string, its JSON and every dump of it are the plain pieces with each secret's redaction
     * between them, and the text with its values leaves only through {@see SecretText::expose()}.
     * A text is UTF-8, and a secret in one too.
     */
    final class SecretText implements JsonSerializable, Stringable
    {
        /**
         * @param list<string|Secret> $segments
         * @throws ValueError where a piece is not UTF-8
         */
        public function __construct(#[SensitiveParameter] array $segments = [])
        {
        }

        /** The text with nothing in it, to be added to. */
        public static function empty(): self
        {
        }

        /** @throws ValueError where it is not UTF-8 */
        public static function of(#[SensitiveParameter] string|Secret|SecretText $value): self
        {
        }

        /** @throws ValueError where `text` is not UTF-8 */
        public function and(#[SensitiveParameter] string $text): self
        {
        }

        /** @throws ValueError where the secret is not UTF-8 */
        public function andSecret(Secret $secret): self
        {
        }

        /** The text with every secret's value, for the code that sends it and nothing else. */
        public function expose(): string
        {
        }

        /** The text with every secret redacted. */
        public function redacted(): string
        {
        }

        /** @param callable(Secret): string $marker what stands in for each secret */
        public function redactedWith(callable $marker): string
        {
        }

        /**
         * The text of a URL as a log or an error shows it: each secret as the bare marker, and the
         * query, a login, a fragment of parameters and a key in the path withheld, though a caller
         * called them plain.
         */
        public function withoutCredentials(): string
        {
        }

        /** @return list<Secret> */
        public function secrets(): array
        {
        }

        /** @return list<Carried> what it keeps of each secret in it that is bound to hosts, in order */
        public function carried(): array
        {
        }

        /** The hosts every bound secret in it may go to, or null where none is bound. */
        public function bound(): ?Bound
        {
        }

        /** The whole text as one secret, named and held to hosts as {@see SecretText::derived()} says. */
        public function whole(): Secret
        {
        }

        /**
         * A secret holding `value`, made from the whole text, such as a URL spelled again: it goes
         * where the text may, under the name of the one bound secret in it, or of its one secret
         * where none is bound, and is issued for no time.
         */
        public function derived(#[SensitiveParameter] string $value): Secret
        {
        }

        public function holdsSecret(): bool
        {
        }

        /** @return list<string|Secret> its pieces, in order, a plain one as its text */
        public function segments(): array
        {
        }

        /**
         * `text` with each of `secrets` in it replaced by what `marker` answers for it. Values
         * that overlap are one run with one stand-in, that of the longest.
         *
         * @param list<Secret> $secrets
         * @param callable(Secret): string $marker
         * @throws ValueError where the text or a secret is not UTF-8
         */
        public static function withoutSecrets(
            #[SensitiveParameter]
            string $text,
            #[SensitiveParameter]
            array $secrets,
            callable $marker,
        ): string {
        }

        public function __toString(): string
        {
        }

        public function jsonSerialize(): string
        {
        }
    }

    /**
     * Keeping a credential out of anything an operator is shown: a settings line keeps its name
     * and loses its value, and a sentence loses the credentials inside it. Text that is not UTF-8
     * is read with each piece that is not replaced by U+FFFD.
     */
    final class Withholder
    {
        /** What is shown in place of a value unless a project words it otherwise. */
        public const string REDACTED = '[REDACTED]';

        /** The one rule a JWT is told by, which PCRE, JavaScript and Rust read alike. */
        public const string JWT = '(?:^|\\\\(?:[nrt]|u[0-9A-Fa-f]{4})|%[0-9A-Fa-f]{2}|[^A-Za-z0-9_-])'
            . '(?:[A-Za-z0-9]*[_-]){0,3}?'
            . '(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+'
            . '|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))';

        /** What is shown in place of a value. */
        public readonly string $marker;

        /** Whether what only may be a credential is withheld too, as {@see self::strict()} says. */
        public readonly bool $isStrict;

        /** The rules, showing `[REDACTED]` in place of a value. */
        public static function standard(): self
        {
        }

        /** The rules, showing `marker` in place of a value; null where it is blank. */
        public static function marking(string $marker): ?self
        {
        }

        /**
         * The same, withholding what only may be a credential too: a run of 20 letters and digits or
         * more that holds both, and what follows a path segment with a word for a credential
         * anywhere in it. What the rules withhold without it, they withhold with it.
         */
        public function strict(): self
        {
        }

        /** Whether a setting of this name holds a credential. */
        public static function isSecret(string $name): bool
        {
        }

        /** `name` as a setting's name is compared: lower case, without `_`, `-` and spaces. */
        public static function plainName(#[SensitiveParameter] string $name): string
        {
        }

        /** @return array{string, string, string}|null what stands before `://`, the login, and the rest */
        public static function login(#[SensitiveParameter] string $value): ?array
        {
        }

        public function withheld(#[SensitiveParameter] string $line): string
        {
        }

        public function withheldText(#[SensitiveParameter] string $text): string
        {
        }

        /** @throws ValueError where `most` is below zero */
        public function excerpt(#[SensitiveParameter] string $said, int $most): string
        {
        }

        /** @param callable(string): bool $vouches which names keep their values */
        public function withheldBy(#[SensitiveParameter] string $line, callable $vouches): string
        {
        }

        public function withoutQuery(#[SensitiveParameter] string $value): string
        {
        }

        public function withoutCredentials(#[SensitiveParameter] string $value): string
        {
        }

        public function pathWithoutCredentials(#[SensitiveParameter] string $path): string
        {
        }
    }
}
