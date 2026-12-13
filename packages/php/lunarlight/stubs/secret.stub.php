<?php

// The classes ext-lunarlight registers for `secret`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Secret\`. A plain value is a `readonly` property, which the
// extension serves by a getter; what may hold a credential is behind a method. It is never loaded:
// the extension defines these classes. The extension's `tests/StubTest.php` holds each class,
// property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Secret {
    use Closure;
    use JsonSerializable;
    use SensitiveParameter;
    use Stringable;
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
     * A secret's value, with the name its configuration gives it where it has one. Its string, its
     * JSON and every dump of it show its redaction, `[REDACTED]` or `[REDACTED:NAME]`; it cannot be
     * serialised, and its value leaves only through {@see Secret::expose()}.
     */
    final class Secret implements JsonSerializable, Stringable
    {
        /** What is shown in place of a secret's value, in every language. */
        public const string REDACTED = '[REDACTED]';

        /** What the configuration calls it, or null where it has no name. */
        public readonly ?string $name;

        public function __construct(#[SensitiveParameter] string $value, ?string $name = null) {}

        /** A secret with no name. */
        public static function of(#[SensitiveParameter] string $value): self {}

        /** The secret `name`, whose value is `value`. */
        public static function named(string $name, #[SensitiveParameter] string $value): self {}

        /** The value, for the code that sends it and nothing else. */
        public function expose(): string {}

        /** `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
        public function redacted(): string {}

        /** Whether `other` has the same name and the same value, compared in constant time. */
        public function sameAs(Secret $other): bool {}

        public function __toString(): string {}

        public function jsonSerialize(): string {}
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
        public function __construct(#[SensitiveParameter] array $segments = []) {}

        /** The text with nothing in it, to be added to. */
        public static function empty(): self {}

        /** @throws ValueError where it is not UTF-8 */
        public static function of(#[SensitiveParameter] string|Secret|SecretText $value): self {}

        /** @throws ValueError where `text` is not UTF-8 */
        public function and(#[SensitiveParameter] string $text): self {}

        /** @throws ValueError where the secret is not UTF-8 */
        public function andSecret(Secret $secret): self {}

        /** The text with every secret's value, for the code that sends it and nothing else. */
        public function expose(): string {}

        /** The text with every secret redacted. */
        public function redacted(): string {}

        /** @param Closure(Secret): string $marker what stands in for each secret */
        public function redactedWith(Closure $marker): string {}

        /** @return list<Secret> */
        public function secrets(): array {}

        public function holdsSecret(): bool {}

        /** @return list<string|Secret> its pieces, in order, a plain one as its text */
        public function segments(): array {}

        /**
         * `text` with each of `secrets` in it replaced by what `marker` answers for it, the
         * longest value first.
         *
         * @param list<Secret> $secrets
         * @param Closure(Secret): string $marker
         * @throws ValueError where the text or a secret is not UTF-8
         */
        public static function withoutSecrets(
            #[SensitiveParameter]
            string $text,
            #[SensitiveParameter]
            array $secrets,
            Closure $marker,
        ): string {}

        public function __toString(): string {}

        public function jsonSerialize(): string {}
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
        public const string JWT = '(?:^|[^A-Za-z0-9_-]|\\\\[nrt]|%[0-9A-Fa-f]{2})'
            . '(eyJ[A-Za-z0-9_-]{11,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+'
            . '|eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*))';

        /** What is shown in place of a value. */
        public readonly string $marker;

        /** The rules, showing `[REDACTED]` in place of a value. */
        public static function standard(): self {}

        /** The rules, showing `marker` in place of a value; null where it is blank. */
        public static function marking(string $marker): ?self {}

        /** Whether a setting of this name holds a credential. */
        public static function isSecret(string $name): bool {}

        /** `name` as a setting's name is compared: lower case, without `_`, `-` and spaces. */
        public static function plainName(#[SensitiveParameter] string $name): string {}

        /** @return array{string, string, string}|null what stands before `://`, the login, and the rest */
        public static function login(#[SensitiveParameter] string $value): ?array {}

        public function withheld(#[SensitiveParameter] string $line): string {}

        public function withheldText(#[SensitiveParameter] string $text): string {}

        /** @throws ValueError where `most` is below zero */
        public function excerpt(#[SensitiveParameter] string $said, int $most): string {}

        /** @param Closure(string): bool $vouches which names keep their values */
        public function withheldBy(#[SensitiveParameter] string $line, Closure $vouches): string {}

        public function withoutQuery(#[SensitiveParameter] string $value): string {}

        public function withoutCredentials(#[SensitiveParameter] string $value): string {}
    }
}
