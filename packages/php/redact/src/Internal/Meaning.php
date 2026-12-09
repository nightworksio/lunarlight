<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * What a key means, where its name has more than one meaning.
 *
 * @internal
 */
final class Meaning
{
    /** What says how something went, and is no password. */
    public const string RESULTS = 'true|false|null|ok|yes|no|done|passed|failed|skipped';

    /** Units a count is written with. */
    public const string UNITS = '%|ns|us|ms|s|m|h|Hz|kHz';

    /**
     * Accounts and services that have a password, as the end of what is before
     * `pass`. None of them ends a word that is something else before it, as `com`
     * does in `compass`.
     */
    public const string ACCOUNTS = 'db|database|sql|postgres|pg|mongo|redis|rabbitmq|amqp|smtp|imap|mail|ftp|ssh|'
        . 'user|username|admin|root|api|http|https|proxy|ldap|vpn|wifi|login|account|'
        . 'server|auth|keystore';

    private const string DIGITS = '0123456789';

    private const string LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';

    /** What Unicode calls white space. */
    private const string SPACE = '[\x09-\x0D\x20\x{85}\x{A0}\x{1680}\x{2000}-\x{200A}'
        . '\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}]';

    /**
     * Whether `value`, all of it, is no credential under a key that has another
     * meaning: `PWD` is also where a shell is, and `pass` how many tests did.
     */
    public static function otherwise(#[SensitiveParameter] string $key, #[SensitiveParameter] string $value): bool
    {
        $key = strtolower($key);
        if (str_ends_with($key, 'pass')) {
            return !self::account($key) && self::result(self::trimmed($value));
        }

        return str_ends_with($key, 'pwd') && self::directory($value);
    }

    /**
     * Whether `number` is no credential under `key`: a count under a key that ends with
     * `pass`, as a text that is one would be. A number is judged by its value, because how
     * it is written differs between languages: `1e16` is `10000000000000000` to one and
     * `1.0E+16` to another. A count is never below zero.
     */
    public static function count(#[SensitiveParameter] string $key, #[SensitiveParameter] int|float $number): bool
    {
        $key = strtolower($key);

        return str_ends_with($key, 'pass') && !self::account($key) && $number >= 0;
    }

    /**
     * Whether `key` is the `pass` of an account or a service: `DB_PASS`, `smtppass`.
     * What is under it is a password, whatever it looks like.
     */
    public static function account(#[SensitiveParameter] string $key): bool
    {
        return preg_match('/(?:' . self::ACCOUNTS . ')-?_?pass$/Di', $key) === 1;
    }

    /**
     * Whether the last word of `key` is as long as `word`, which it ends with: after
     * something that is no letter, or as a capital after a small one.
     */
    public static function lastWord(#[SensitiveParameter] string $key, string $word): bool
    {
        return preg_match('/(?:[^A-Za-z]|[a-z](?=[A-Z])).{' . \strlen($word) . '}$/Ds', $key) === 1;
    }

    /** Whether there is nothing but white space in `text`. */
    public static function blank(#[SensitiveParameter] string $text): bool
    {
        return preg_match('/^' . self::SPACE . '*$/Du', $text) === 1;
    }

    /** `text` without the white space around it, or all of it where it is not UTF-8. */
    private static function trimmed(#[SensitiveParameter] string $text): string
    {
        $around = '/^' . self::SPACE . '++|(?<!' . self::SPACE . ')' . self::SPACE . '++$/Du';

        return preg_replace($around, '', $text) ?? $text;
    }

    /**
     * Whether `value` says how something went: a word for it, or a count, such as
     * `12`, `0.5`, `98%`, `12ms`, `12/12` and `12 of 12`.
     */
    private static function result(#[SensitiveParameter] string $value): bool
    {
        // The digits after a point are read only after one: `[0-9]+\.?[0-9]*` tries every way of
        // parting a run of digits between its two runs before it gives up on what follows them.
        $amount = '(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:' . self::UNITS . ')?';

        return preg_match('/^(?i:' . self::RESULTS . ')$/D', $value) === 1
            || preg_match("/^{$amount}(?:(?: of |\\/){$amount})?$/D", $value) === 1;
    }

    /**
     * Whether `value` is a path. A password may begin with a slash as well, and is
     * told by the rest: one name of eight or more that mixes digits into its letters,
     * or a sign that Base64 has and a path has not.
     */
    private static function directory(#[SensitiveParameter] string $value): bool
    {
        $drive = preg_match('#^[\x00-\x7F]:\\\\#', $value) === 1;
        $relative = \in_array($value, ['~', '.', '..'], true)
            || Lists::any(['~/', './', '../'], static fn(
                #[SensitiveParameter]
                string $start,
            ): bool => str_starts_with($value, $start));
        $name = substr($value, 1);
        $random = !str_contains($name, '/')
            && \strlen($name) >= 8
            && strpbrk($name, self::DIGITS) !== false
            && strpbrk($name, self::LETTERS) !== false;
        $absolute = str_starts_with($value, '/') && !$random && strpbrk($value, '+=') === false;

        return $drive || $relative || $absolute;
    }
}
