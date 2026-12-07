<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Internal;

use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Reason;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * The parameters of a request, in the order they are sent, written as
 * `application/x-www-form-urlencoded`.
 *
 * OAuth writes a token request's body and an authorization request's query in this form (RFC
 * 6749, appendix B). It is written as the URL Standard serialises it, which `URLSearchParams` and
 * every browser follow: ASCII letters, digits and `*-._` as they are, a space as `+`, and every
 * other byte of the UTF-8 as `%XX` in capitals. A server decodes all of these alike, and one
 * spelling for every language lets a vector hold the body itself.
 *
 * A credential is held as a {@see Secret}, so a dump of a form shows it as its redaction.
 *
 * @internal
 */
final class Form
{
    /** @var list<array{string, string|Secret}> */
    private array $pairs = [];

    /**
     * The form with `name` set to `value`.
     *
     * @throws Failure {@see Reason::Setting} where the name or the value is empty, or the form has
     *                 a parameter of that name already: OAuth refuses a request that names one
     *                 twice (RFC 6749, section 3.2)
     */
    public function add(string $name, #[SensitiveParameter] string|Secret $value): void
    {
        if ($name === '' || self::sent($value) === '' || $this->has($name)) {
            throw new Failure(Reason::Setting);
        }
        $this->pairs[] = [$name, $value];
    }

    /**
     * The form with `name` given again, as a token exchange gives each of its resources and
     * audiences (RFC 8693, section 2.1).
     *
     * @throws Failure {@see Reason::Setting} where the value is empty
     */
    public function again(string $name, #[SensitiveParameter] string $value): void
    {
        if ($value === '') {
            throw new Failure(Reason::Setting);
        }
        $this->pairs[] = [$name, $value];
    }

    /** Whether it has a parameter named `name`. */
    public function has(string $name): bool
    {
        return array_any($this->pairs, static fn(array $pair): bool => $pair[0] === $name);
    }

    /**
     * Every parameter of `other` after its own, where none of them names one it has. A name
     * `other` gives twice, as it gives each of its resources, it keeps twice.
     *
     * @throws Failure {@see Reason::Setting}
     */
    public function then(self $other): void
    {
        if (array_any($other->pairs, fn(array $pair): bool => $this->has($pair[0]))) {
            throw new Failure(Reason::Setting);
        }
        $this->pairs = [...$this->pairs, ...$other->pairs];
    }

    /** The parameters, written. */
    public function written(): string
    {
        return implode('&', array_map(
            static fn(array $pair): string => self::encoded($pair[0]) . '=' . self::encoded(self::sent($pair[1])),
            $this->pairs,
        ));
    }

    /** `text` written as one value of the form. */
    public static function encoded(#[SensitiveParameter] string $text): string
    {
        // `urlencode` writes `*` as `%2A`, and no other byte so; the URL Standard leaves it be.
        return str_replace('%2A', '*', urlencode($text));
    }

    private static function sent(#[SensitiveParameter] string|Secret $value): string
    {
        return $value instanceof Secret ? $value->expose() : $value;
    }
}
