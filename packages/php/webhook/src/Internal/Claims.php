<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use Lunarlight\Webhook\OpenId;
use SensitiveParameter;

/**
 * What an ID token claims, read as text, and the patterns a caller holds a claim to.
 *
 * A CI's token says which repository, branch and workflow it was issued to, and an endpoint that
 * takes tokens from one organisation states that as a pattern: `org/*`. The pattern and the claim
 * are cut at each `/` into as many parts as each other, and each part of the claim matches its part
 * of the pattern, where `*` stands for any run of characters and `?` for any one, neither of which
 * reaches past a `/`. Case counts.
 *
 * @internal
 */
final class Claims
{
    /**
     * The claim `name` of `claims`, as text: a string as it is, a whole number in decimal, and
     * `true` or `false`. Nothing for any other value, or none.
     *
     * @param array<mixed> $claims
     */
    public static function text(#[SensitiveParameter] array $claims, string $name): ?string
    {
        $value = $claims[$name] ?? null;
        if (\is_string($value)) {
            return $value;
        }
        if (\is_bool($value)) {
            return $value ? 'true' : 'false';
        }
        $number = OpenId::seconds($value);

        return $number === null ? null : (string) $number;
    }

    /** Whether the whole of `claim` matches `pattern`. */
    public static function matches(string $pattern, #[SensitiveParameter] string $claim): bool
    {
        $wanted = explode('/', $pattern);
        $parts = explode('/', $claim);
        if (\count($wanted) !== \count($parts)) {
            return false;
        }
        foreach ($wanted as $at => $part) {
            if (!self::wildcards($part, $parts[$at])) {
                return false;
            }
        }

        return true;
    }

    /**
     * Whether the whole of `text` matches `pattern`, one character at a time. It walks the pattern
     * once, keeping for every place in the text whether the pattern so far can end there, so it
     * takes time in proportion to the two lengths multiplied, whatever the pattern holds.
     */
    private static function wildcards(string $pattern, #[SensitiveParameter] string $text): bool
    {
        $characters = self::characters($text);
        $matched = [true, ...array_fill(0, \count($characters), false)];
        foreach (self::characters($pattern) as $wanted) {
            if ($wanted === '*') {
                $reached = false;
                foreach ($matched as $at => $before) {
                    $reached = $reached || $before;
                    $matched[$at] = $reached;
                }
            } else {
                $next = [false];
                foreach ($characters as $at => $character) {
                    $next[] = $matched[$at] && ($wanted === '?' || $wanted === $character);
                }
                $matched = $next;
            }
        }

        return $matched[\count($characters)];
    }

    /** @return list<string> the characters of `text`, each of however many bytes */
    private static function characters(#[SensitiveParameter] string $text): array
    {
        $characters = preg_split('//u', $text, -1, PREG_SPLIT_NO_EMPTY);

        return $characters === false ? [] : $characters;
    }
}
