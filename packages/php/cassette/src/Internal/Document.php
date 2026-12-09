<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Cassette\Cassette;
use SensitiveParameter;

/**
 * Changing what a JSON document says, and not one byte around it.
 *
 * A document that is parsed and written again has other spaces, other numbers and no member
 * twice. So it is changed as text: each value is found where it stands, and what is not changed
 * is copied.
 *
 * @internal
 */
final class Document
{
    /** The members that name what the member `value` beside them is. */
    public const array NAMING = ['name', 'key', 'header'];

    /** The members that hold what is named beside them. */
    public const array NAMED = ['value', 'values'];

    /** The signs `apart` reads: those that open or close a string, a list or an object. */
    private const string SIGNS = '"\\{}[]';

    /** `text` as `by` rewrites it, or null where it is no JSON document: an object or a list. */
    public static function rewritten(#[SensitiveParameter] string $text, Rewrite $by): ?string
    {
        $start = Text::trimStart($text);
        if (!str_starts_with($start, '{') && !str_starts_with($start, '[')) {
            return null;
        }

        return Json::decoded($text) === null ? null : self::value($text, $by);
    }

    private static function value(#[SensitiveParameter] string $raw, Rewrite $by): string
    {
        // A value of a document that opens as an object or a list is one, and closes as it.
        $core = Text::trim($raw);
        $inner = substr($core, 1, -1);
        if (str_starts_with($core, '{')) {
            $written = '{' . self::members($inner, $by) . '}';
        } elseif (str_starts_with($core, '[')) {
            $written = '[' . self::items($inner, $by) . ']';
        } elseif (($text = Json::string($core)) !== null) {
            $written = self::changed($core, $text, $by->text($text));
        } elseif (preg_match('/\A[0-9]*\z/', $core) === 1) {
            $written = self::changed($core, $core, $by->text($core));
        } else {
            $written = $core;
        }

        return self::inPlace($raw, $written);
    }

    /** `raw`, which says `text`, or `next` where that is something else. */
    private static function changed(
        #[SensitiveParameter]
        string $raw,
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        string $next,
    ): string {
        if ($next === $text) {
            return $raw;
        }

        return $raw === $text && Json::isNumber($next) ? $next : Json::quoted($next);
    }

    /** `written` with the space that is around `raw`. */
    private static function inPlace(#[SensitiveParameter] string $raw, #[SensitiveParameter] string $written): string
    {
        $before = \strlen($raw) - \strlen(Text::trimStart($raw));
        $after = max(\strlen(Text::trimEnd($raw)), $before);

        return substr($raw, 0, $before) . $written . substr($raw, $after);
    }

    /** A marker in place of `raw`, or `raw` where it is one. */
    private static function taken(#[SensitiveParameter] string $raw): string
    {
        $text = Json::string($raw);

        return $text !== null && Marked::alone($text) ? $raw : self::inPlace($raw, Json::quoted(Cassette::REDACTED));
    }

    /** @param list<string> $of */
    private static function isOneOf(#[SensitiveParameter] string $name, #[SensitiveParameter] array $of): bool
    {
        return Lists::any($of, static fn(#[SensitiveParameter] string $one): bool => Text::sameName($name, $one));
    }

    private static function members(#[SensitiveParameter] string $inner, Rewrite $by): string
    {
        $found = [];
        foreach (self::apart($inner, ',') as $member) {
            $raw = self::apart($member, ':')[0];
            $name = Json::string($raw);
            // Every member of a document is a name and a value, and an empty object has none.
            if ($name !== null) {
                $found[] = [$raw, $name, substr($member, \strlen($raw) + 1)];
            }
        }
        if ($found === []) {
            return $inner;
        }
        // The attribute stands on a line of its own: a coverage report counts no line an attribute
        // is on, and on the call's first line it would leave the call only its last, which never runs.
        $announced = Lists::any($found, static function (
            #[SensitiveParameter]
            array $member,
        ) use ($by): bool {
            $said = self::isOneOf($member[1], self::NAMING) ? Json::string($member[2]) : null;

            return $said !== null && $by->announces($said);
        });
        $written = [];
        foreach ($found as [$raw, $name, $held]) {
            // The value is read before its name, so that ids are counted in the order they are written.
            $takes = ($announced && self::isOneOf($name, self::NAMED)) || $by->takes($name, $held);
            $value = $takes ? self::taken($held) : self::value($held, $by);
            $written[] = self::inPlace($raw, self::changed(Text::trim($raw), $name, $by->text($name))) . ':' . $value;
        }

        return implode(',', $written);
    }

    /** The items of a list. A list of two may be a header and its value. */
    private static function items(#[SensitiveParameter] string $inner, Rewrite $by): string
    {
        $all = self::apart($inner, ',');
        if (\count($all) === 2) {
            [$name, $held] = $all;
            $header = Json::string($name);
            if ($header !== null && Credentials::carries($header) && Json::string($held) !== null) {
                return "{$name}," . self::taken($held);
            }
        }

        return implode(',', Lists::map(static fn(
            #[SensitiveParameter]
            string $item,
        ): string => self::value($item, $by), $all));
    }

    /**
     * `inner` cut at each `at` that is in no string, list or object within it. A run of bytes
     * that are none of the signs is passed over at once, and after it no sign is escaped.
     *
     * @return non-empty-list<string>
     */
    private static function apart(#[SensitiveParameter] string $inner, #[SensitiveParameter] string $at): array
    {
        $quoted = false;
        $escaped = false;
        $depth = 0;
        $parts = [];
        $from = 0;
        $length = \strlen($inner);
        $signs = self::SIGNS;
        for ($index = 0; $index < $length; ++$index) {
            $skipped = strcspn($inner, "{$signs}{$at}", $index);
            if ($skipped > 0) {
                $index += $skipped - 1;
                $escaped = false;

                continue;
            }
            $character = $inner[$index];
            if (!$quoted && $depth === 0 && $character === $at) {
                $parts[] = substr($inner, $from, $index - $from);
                $from = $index + 1;
            }
            if (!$quoted && ($character === '{' || $character === '[')) {
                ++$depth;
            } elseif (!$quoted && ($character === '}' || $character === ']')) {
                --$depth;
            } else {
                $quoted = $quoted !== ($character === '"' && !$escaped);
            }
            $escaped = $quoted && $character === '\\' && !$escaped;
        }
        $parts[] = substr($inner, $from);

        return $parts;
    }
}
