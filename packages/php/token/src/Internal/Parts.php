<?php

declare(strict_types=1);

namespace Lunarlight\Token\Internal;

use Lunarlight\Crypto\Base64Url;
use Lunarlight\Token\Format;
use Lunarlight\Token\Kind;
use Lunarlight\Token\TokenError;
use SensitiveParameter;

/**
 * The parts of a token that was read, before anything it says is believed, and a token's parts
 * written the one way they are written.
 *
 * @internal
 */
final readonly class Parts
{
    /** A key id or a purpose. */
    private const string NAME = '/^[A-Za-z0-9_-]{1,64}$/D';

    /** {@see Format::VERSION_PREFIX} and digits, as the first part of a token of any version is written. */
    private const string VERSIONED = '/^' . Format::VERSION_PREFIX . '[0-9]+$/D';

    /** A second in decimal, with no sign and no leading zero, of at most eleven digits. */
    private const string SECOND = '/^(?:0|[1-9][0-9]{0,10})$/D';

    private function __construct(
        /** The id of the key it is signed under. */
        #[SensitiveParameter]
        public string $keyId,
        /** What it is for. */
        #[SensitiveParameter]
        public string $purpose,
        /** When it was issued, in seconds since 1970. */
        public int $issued,
        /** When it expires, in seconds since 1970. */
        public int $expires,
        /** The caller's subject, where it has one. */
        #[SensitiveParameter]
        public ?string $subject,
        /** The token up to its last `.`, which the signature is made over after {@see Format::LABEL}. */
        #[SensitiveParameter]
        public string $signed,
        /** The signature's bytes. */
        #[SensitiveParameter]
        public string $signature,
    ) {}

    /**
     * The parts of `token`.
     *
     * @throws TokenError as `unknown_version` where its first part is {@see Format::VERSION_PREFIX}
     *                    and digits other than {@see Format::TOKEN_VERSION}'s, and `malformed` where it is
     *                    no token of this form
     */
    public static function read(#[SensitiveParameter] string $token): self
    {
        if (\strlen($token) > Format::MOST_TOKEN_BYTES) {
            throw new TokenError(Kind::Malformed);
        }
        $parts = explode('.', $token);
        if ($parts[0] !== Format::TOKEN_VERSION) {
            throw new TokenError(preg_match(self::VERSIONED, $parts[0]) === 1 ? Kind::UnknownVersion : Kind::Malformed);
        }
        if (\count($parts) !== 8) {
            throw new TokenError(Kind::Malformed);
        }
        [, $keyId, $purpose, $issued, $expires, $nonce, $subject, $signature] = $parts;
        if (!self::name($keyId) || !self::name($purpose)) {
            throw new TokenError(Kind::Malformed);
        }
        $issued = self::second($issued);
        $expires = self::second($expires);
        // Both are at most eleven digits, so the difference is far within an integer.
        if ($issued === null || $expires === null || $expires - $issued < 1 || $expires - $issued > Format::MOST_LIFE) {
            throw new TokenError(Kind::Malformed);
        }
        if (\strlen(Base64Url::decoded($nonce) ?? '') !== Format::NONCE_BYTES) {
            throw new TokenError(Kind::Malformed);
        }
        $subject = $subject === '' ? null : self::subject($subject);
        // A signature of no bytes is no part; one of another length than its key's is read here, and
        // refused once its key is known.
        $signature = Base64Url::decoded($signature) ?? '';
        if ($signature === '') {
            throw new TokenError(Kind::Malformed);
        }

        return new self(
            $keyId,
            $purpose,
            $issued,
            $expires,
            $subject,
            substr($token, 0, (int) strrpos($token, '.')),
            $signature,
        );
    }

    /** The token's parts up to its signature, joined as a token writes them. */
    public static function unsigned(
        #[SensitiveParameter]
        string $keyId,
        #[SensitiveParameter]
        string $purpose,
        int $issued,
        int $expires,
        #[SensitiveParameter]
        string $nonce,
        #[SensitiveParameter]
        ?string $subject,
    ): string {
        $subject = $subject === null ? '' : Base64Url::encoded($subject);

        return \sprintf(
            '%s.%s.%s.%d.%d.%s.%s',
            Format::TOKEN_VERSION,
            $keyId,
            $purpose,
            $issued,
            $expires,
            Base64Url::encoded($nonce),
            $subject,
        );
    }

    /** What a token's signature is made over: {@see Format::LABEL}, then `unsigned`. */
    public static function signed(#[SensitiveParameter] string $unsigned): string
    {
        return Format::LABEL . $unsigned;
    }

    /** Whether `text` is 1 to {@see Format::MOST_NAME_BYTES} of the ASCII letters, digits, `-` and `_`. */
    public static function name(#[SensitiveParameter] string $text): bool
    {
        return preg_match(self::NAME, $text) === 1;
    }

    /** The second `text` writes, where it is written as a token writes one. */
    private static function second(#[SensitiveParameter] string $text): ?int
    {
        return preg_match(self::SECOND, $text) === 1 ? (int) $text : null;
    }

    /** The subject `text` writes: 1 to {@see Format::MOST_SUBJECT_BYTES} bytes of UTF-8. */
    private static function subject(#[SensitiveParameter] string $text): string
    {
        $bytes = Base64Url::decoded($text) ?? '';
        if ($bytes === '' || \strlen($bytes) > Format::MOST_SUBJECT_BYTES || !mb_check_encoding($bytes, 'UTF-8')) {
            throw new TokenError(Kind::Malformed);
        }

        return $bytes;
    }
}
