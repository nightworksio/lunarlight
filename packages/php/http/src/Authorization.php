<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Http\Internal\Field;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * The credentials of one `Authorization` value, as RFC 9110 writes them and the Rust crate's
 * `Authorization` reads them: a scheme, matched without regard to case, and the token68 or the
 * parameters it carries, each held as a secret.
 */
final readonly class Authorization
{
    /** The most bytes of an `Authorization` value that are read. */
    public const int MOST_BYTES = 16 << 10;

    /** The most parameters read on one credential. */
    public const int MOST_PARAMETERS = 16;

    /**
     * @param list<array{string, Secret}> $parameters each name in lower case and its value
     */
    private function __construct(
        private string $scheme,
        private ?Secret $token68,
        private array $parameters,
    ) {}

    /**
     * One `Authorization` value read as RFC 9110 writes credentials; null where it is longer than
     * {@see Authorization::MOST_BYTES}, has more than {@see Authorization::MOST_PARAMETERS}
     * parameters or one named twice, or is not wholly in the grammar.
     */
    public static function parse(#[SensitiveParameter] string $value): ?self
    {
        if (\strlen($value) > self::MOST_BYTES) {
            return null;
        }
        $text = trim($value, " \t");
        $at = 0;
        $scheme = Field::token($text, $at);
        if ($scheme === null) {
            return null;
        }
        $length = \strlen($text);
        if ($at === $length) {
            return new self($scheme, null, []);
        }
        if ($text[$at] !== ' ' && $text[$at] !== "\t") {
            return null;
        }
        $at += strspn($text, " \t", $at);
        $rest = substr($text, $at);
        if (preg_match('/\A[A-Za-z0-9\-._~+\/]+=*\z/', $rest) === 1) {
            return new self($scheme, Secret::of($rest), []);
        }
        $parameters = [];
        $names = [];
        while (true) {
            $at += strspn($text, " \t,", $at);
            if ($at === $length) {
                return new self($scheme, null, $parameters);
            }
            $name = Field::token($text, $at);
            $at += strspn($text, " \t", $at);
            if ($name === null || ($text[$at] ?? '') !== '=') {
                return null;
            }
            ++$at;
            $at += strspn($text, " \t", $at);
            if (($text[$at] ?? '') === '"') {
                ++$at;
                $said = Field::quoted($text, $at);
            } else {
                $said = Field::token($text, $at);
            }
            $name = strtolower($name);
            if ($said === null || isset($names[$name]) || \count($parameters) === self::MOST_PARAMETERS) {
                return null;
            }
            $names[$name] = true;
            $parameters[] = [$name, Secret::of($said)];
            $at += strspn($text, " \t", $at);
            if ($at < $length && $text[$at++] !== ',') {
                return null;
            }
        }
    }

    /**
     * The credentials `headers` carry: those of the one `Authorization` field, and null where there
     * is none, where there are two, or where it is no credential.
     *
     * @param list<array{string, string}> $headers
     */
    public static function read(#[SensitiveParameter] array $headers): ?self
    {
        $sent = array_values(array_filter(
            $headers,
            static fn(array $header): bool => strcasecmp($header[0], 'authorization') === 0,
        ));

        return \count($sent) === 1 ? self::parse($sent[0][1]) : null;
    }

    /** The scheme, as it was written. */
    public function scheme(): string
    {
        return $this->scheme;
    }

    /** Whether the credentials are of `scheme`, whatever the case of either. */
    public function is(string $scheme): bool
    {
        return strcasecmp($this->scheme, $scheme) === 0;
    }

    /** The token68 the credentials carry in place of parameters, where they carry one. */
    public function token68(): ?Secret
    {
        return $this->token68;
    }

    /** The value of the parameter `name`, whatever its case, where it was written. */
    public function parameter(string $name): ?Secret
    {
        $name = strtolower($name);
        foreach ($this->parameters as [$held, $said]) {
            if ($held === $name) {
                return $said;
            }
        }

        return null;
    }

    /**
     * Every parameter, in the order written, each name in lower case.
     *
     * @return list<array{string, Secret}>
     */
    public function parameters(): array
    {
        return $this->parameters;
    }

    /** The bearer token: the token68 of credentials of the `Bearer` scheme, in any case. */
    public function bearer(): ?Secret
    {
        return $this->is('Bearer') ? $this->token68 : null;
    }

    /**
     * The user and the password of credentials of the `Basic` scheme, in any case: its token68 read
     * as base64, padded as it writes it, and parted at the first `:`; null where it is no such pair
     * in UTF-8.
     *
     * @return ?array{Secret, Secret}
     */
    public function basic(): ?array
    {
        $token = $this->is('Basic') ? $this->token68?->expose() : null;
        $decoded = $token === null ? false : base64_decode($token, true);
        if ($decoded === false || base64_encode($decoded) !== $token || preg_match('//u', $decoded) !== 1) {
            return null;
        }
        $parts = explode(':', $decoded, 2);

        return \count($parts) === 2 ? [Secret::of($parts[0]), Secret::of($parts[1])] : null;
    }
}
