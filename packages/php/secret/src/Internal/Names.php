<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Text;
use SensitiveParameter;

/**
 * What a name says about the value after it.
 *
 * @internal
 */
final class Names
{
    /**
     * The words that name a credential itself: a setting called by one is secret, and a path
     * segment after one is the credential it names.
     */
    public const array KEY_MARKERS = ['KEY', 'PASS', 'SECRET', 'TOKEN', 'PRIVATE', 'CREDENTIAL', 'BEARER'];

    /**
     * The words that name the account or the sign-in a credential belongs to: a setting called
     * by one is secret too. A path segment after one is not withheld, because a path names
     * accounts and sign-ins by their routes.
     */
    public const array ACCOUNT_MARKERS = ['AUTH', 'USER', 'SESSION', 'COOKIE'];

    /**
     * Names that are a credential only as a whole word, being too short to look for inside a
     * longer one: a session cookie is called `SID`, and `INSIDE` is not one.
     */
    public const array SECRET_WORDS = ['SID'];

    /**
     * Headers whose whole value is a credential, whatever it is written in. A scheme comes
     * first and the credential second, and a cookie line is a list of pairs, so the rest of
     * the line goes rather than the next word.
     */
    public const array SECRET_HEADERS = ['AUTHORIZATION', 'PROXY-AUTHORIZATION', 'COOKIE', 'SET-COOKIE'];

    /** Whether a setting's value must be withheld when configuration is displayed. */
    public static function isSecret(#[SensitiveParameter] string $key): bool
    {
        $upper = strtoupper($key);
        foreach ([...self::KEY_MARKERS, ...self::ACCOUNT_MARKERS] as $marker) {
            if (str_contains($upper, $marker)) {
                return true;
            }
        }

        return array_intersect(Pcre::pieces('/[^A-Z0-9]+/', $upper), self::SECRET_WORDS) !== [];
    }

    /** Whether a name is a header whose whole value is a credential. */
    public static function hidesTheLine(#[SensitiveParameter] string $name): bool
    {
        return \in_array(strtoupper($name), self::SECRET_HEADERS, true);
    }

    /**
     * Whether a run of text is written the way a setting is named: one word, of nothing but
     * the characters names are built from, so `api_key` and `X-Api-Key` are names and `the
     * indexer refused the key` is not.
     */
    public static function readsAsName(#[SensitiveParameter] string $text): bool
    {
        return preg_match('/^[\p{Alphabetic}\p{N}_.-]+$/uD', $text) === 1;
    }

    /**
     * Whether a word reads as the name of a field rather than as a word in a sentence.
     *
     * A word in a sentence is letters, capitalised at most at its front. A field's name
     * carries a separator, shouts, or changes case mid-word. Without this, every clause that
     * ends on one of the marker words takes the rest of its sentence with it.
     */
    public static function namesAField(#[SensitiveParameter] string $word): bool
    {
        return preg_match('/^(?:\p{Alphabetic}(?:(?=\p{Lowercase})\p{Alphabetic})*)?$/uD', $word) !== 1;
    }

    /**
     * Whether a name and what follows it read as a setting rather than as the front of a
     * sentence: a name spelled like a field is a field wherever it appears, and one spelled
     * like a word is one only where what follows is a value rather than a clause.
     */
    public static function readsAsSetting(#[SensitiveParameter] string $name, #[SensitiveParameter] string $value): bool
    {
        return self::namesAField($name) || \count(Text::words($value)) === 1;
    }

    /** Whether a path segment names a credential, so the segment after it is that credential. */
    public static function namesAKey(#[SensitiveParameter] string $segment): bool
    {
        $upper = strtoupper($segment);

        return array_any(self::KEY_MARKERS, static fn(string $marker): bool => str_contains($upper, $marker));
    }
}
