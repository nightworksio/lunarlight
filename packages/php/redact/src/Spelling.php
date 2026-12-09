<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Native\Redact\Spelling as NativeSpelling;
use Lunarlight\Redact\Internal\Spelled;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * One way a text carries a value, by its name in every language.
 *
 * A redactor looks for a known value as it is written. A service that echoes it back has often
 * written it again: into a URL, a form, a JSON string or Base64. Each of those is a value of its
 * own to look for, and {@see self::spellings()} answers the ones a caller hands to a
 * {@see Redactor} beside the value.
 *
 * Where ext-lunarlight of this version is loaded, the extension spells a value that is UTF-8,
 * and the code here one that is not.
 */
enum Spelling: string
{
    /** As it is. */
    case Written = 'written';

    /**
     * Percent-encoded as RFC 3986 has a URL's query or path carry it: every byte but a letter, a
     * digit, `-`, `.`, `_` and `~` as `%` and two upper-case hexadecimal digits.
     */
    case Url = 'url';

    /**
     * As a form carries it, `application/x-www-form-urlencoded`: a space as `+`, and every byte
     * but a letter, a digit, `*`, `-`, `.` and `_` as `%` and two upper-case hexadecimal digits.
     */
    case Form = 'form';

    /**
     * As a form carries it, but with a space as `%20` and not as `+`, as some clients write one:
     * every byte but a letter, a digit, `*`, `-`, `.` and `_` as `%` and two upper-case
     * hexadecimal digits.
     */
    case FormSpaced = 'form_spaced';

    /**
     * Inside a JSON string, without its quotes: `"` and `\` escaped, a control character as `\n`,
     * `\r`, `\t`, `\b`, `\f` or `\u` and four lower-case hexadecimal digits, and nothing else
     * escaped.
     */
    case Json = 'json';

    /** Base64 with `+` and `/`, padded with `=`. */
    case Base64 = 'base64';

    /** Base64 with `+` and `/`, without padding. */
    case Base64Unpadded = 'base64_unpadded';

    /** Base64 with `-` and `_`, as a URL carries it, padded with `=`. */
    case Base64Url = 'base64url';

    /** Base64 with `-` and `_`, without padding, as a JWT carries it. */
    case Base64UrlUnpadded = 'base64url_unpadded';

    /** `value` in this spelling. */
    public function of(#[SensitiveParameter] string $value): string
    {
        return Extension::answers('redact') && Utf8::is($value)
            ? NativeSpelling::of($this->value, $value)
            : Spelled::of($this, $value);
    }

    /**
     * `secret` in every spelling, each text once, in the order of {@see self::cases()}. Each
     * carries the secret's name, so a report counts it under the name the secret has.
     *
     * A blank secret has no spellings: it is in every text.
     *
     * @return list<Secret>
     */
    public static function spellings(Secret $secret): array
    {
        return self::each($secret, false);
    }

    /**
     * The same as {@see self::spellings()}, with each spelling also in lower case and in upper
     * case, for a service that writes back what it was sent in a case of its own: a hexadecimal
     * token, or the digits of a percent-encoding. Each spelling is followed by its lower case and
     * then its upper case, and each text is kept the first time it comes.
     *
     * The case is changed for the letters `A` to `Z` alone. Which other letters have a case, and
     * what it is, differs between languages and their versions, and the answer must be the same
     * in each.
     *
     * @return list<Secret>
     */
    public static function spellingsInEitherCase(Secret $secret): array
    {
        return self::each($secret, true);
    }

    /**
     * @internal Whether `text` is nothing but white space, which is in every text. A text that is
     *           no UTF-8 is none.
     */
    public static function blank(#[SensitiveParameter] string $text): bool
    {
        return preg_match('/^\p{White_Space}*$/Du', $text) === 1;
    }

    /**
     * Every spelling of `secret`, once each, and in either case where `eitherCase`.
     *
     * @return list<Secret>
     */
    private static function each(Secret $secret, bool $eitherCase): array
    {
        $value = $secret->expose();
        $texts = Extension::answers('redact') && Utf8::is($value)
            ? NativeSpelling::spellings($value, $eitherCase)
            : Spelled::all($value, $eitherCase);

        return Lists::map(
            static fn(
                #[SensitiveParameter]
                string $text,
            ): Secret => $secret->name === null ? Secret::of($text) : Secret::named(
                $secret->name,
                $text,
            ),
            $texts,
        );
    }
}
