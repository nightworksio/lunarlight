<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use Lunarlight\Http\Response;
use SensitiveParameter;

/**
 * The links a response points onward with, in its `Link` fields (RFC 8288), read as the Rust crate
 * `lunarlight-http` reads them: each target as written, unresolved, with the relations its first
 * `rel` names.
 *
 * @internal
 */
final class Links
{
    /** The most bytes of `Link` read, all its fields together. */
    private const int MOST_BYTES = 16 << 10;

    /** The most links read from one response. */
    private const int MOST_LINKS = 64;

    /** The most parameters read on one link. */
    private const int MOST_PARAMETERS = 16;

    /** A token (RFC 9110, section 5.6.2). */
    private const string TOKEN = "/\\G[!#$%&'*+\\-.^_`|~0-9A-Za-z]+/";

    /**
     * Every link of `response`, each its target and its relations, in the order they were written;
     * null where its fields are longer or hold more links than are read, or are not written as RFC
     * 8288 says.
     *
     * @return ?list<array{string, list<string>}>
     */
    public static function of(Response $response): ?array
    {
        $links = [];
        $length = 0;
        foreach ($response->headers as [$name, $value]) {
            if (strcasecmp($name, 'link') !== 0) {
                continue;
            }
            $length += \strlen($value);
            if ($length > self::MOST_BYTES) {
                return null;
            }
            $read = self::parse($value);
            if ($read === null) {
                return null;
            }
            $links = [...$links, ...$read];
            if (\count($links) > self::MOST_LINKS) {
                return null;
            }
        }

        return $links;
    }

    /**
     * The link of `links` that is `relation` to the response, whatever its case, where one is.
     *
     * @param list<array{string, list<string>}> $links
     */
    public static function target(#[SensitiveParameter] array $links, #[SensitiveParameter] string $relation): ?string
    {
        foreach ($links as [$target, $relations]) {
            foreach ($relations as $held) {
                if (strcasecmp($held, $relation) === 0) {
                    return $target;
                }
            }
        }

        return null;
    }

    /**
     * Every link in `text`, one value of a `Link` field.
     *
     * @return ?list<array{string, list<string>}>
     */
    private static function parse(#[SensitiveParameter] string $text): ?array
    {
        $links = [];
        $at = 0;
        $end = \strlen($text);
        while (true) {
            $at += strspn($text, " \t", $at);
            if ($at === $end) {
                return $links;
            }
            // An empty element of a list is read past (RFC 9110, section 5.6.1).
            if ($text[$at] === ',') {
                ++$at;

                continue;
            }
            if (\count($links) === self::MOST_LINKS) {
                return null;
            }
            $link = self::link($text, $at);
            if ($link === null) {
                return null;
            }
            $links[] = $link;
            $at += strspn($text, " \t", $at);
            if ($at < $end) {
                if ($text[$at] !== ',') {
                    return null;
                }
                ++$at;
            }
        }
    }

    /**
     * `<target>` and its parameters, from `at`, which is moved past them.
     *
     * @return ?array{string, list<string>}
     */
    private static function link(#[SensitiveParameter] string $text, int &$at): ?array
    {
        if ($text[$at] !== '<') {
            return null;
        }
        $close = strpos($text, '>', $at + 1);
        if ($close === false) {
            return null;
        }
        $target = substr($text, $at + 1, $close - $at - 1);
        if (preg_match('/[<\p{White_Space}\p{Cc}]/u', $target) !== 0) {
            return null;
        }
        $at = $close + 1;
        $relations = null;
        $count = 0;
        while (true) {
            $at += strspn($text, " \t", $at);
            if (($text[$at] ?? '') !== ';') {
                break;
            }
            ++$at;
            if ($count === self::MOST_PARAMETERS) {
                return null;
            }
            ++$count;
            $parameter = self::parameter($text, $at);
            if ($parameter === null) {
                return null;
            }
            if ($relations === null && $parameter[0] === 'rel') {
                $relations = preg_split('/[ \t\n\f\r]+/', $parameter[1], flags: PREG_SPLIT_NO_EMPTY);
            }
        }

        return [$target, $relations === false || $relations === null ? [] : $relations];
    }

    /**
     * `name`, `name=token` or `name="quoted"`, after its `;`, its name in lower case.
     *
     * @return ?array{string, string}
     */
    private static function parameter(#[SensitiveParameter] string $text, int &$at): ?array
    {
        $at += strspn($text, " \t", $at);
        if (preg_match(self::TOKEN, $text, $name, 0, $at) !== 1) {
            return null;
        }
        $at += \strlen($name[0]);
        $at += strspn($text, " \t", $at);
        if (($text[$at] ?? '') !== '=') {
            return [strtolower($name[0]), ''];
        }
        ++$at;
        $at += strspn($text, " \t", $at);
        if (($text[$at] ?? '') === '"') {
            ++$at;
            $value = self::quoted($text, $at);
        } else {
            $value = preg_match(self::TOKEN, $text, $token, 0, $at) === 1 ? $token[0] : null;
            $at += $value === null ? 0 : \strlen($value);
        }

        return $value === null ? null : [strtolower($name[0]), $value];
    }

    /**
     * The rest of a quoted string, after its opening quote, with each escaped character taken as
     * itself (RFC 9110, section 5.6.4); null where it is not closed, or holds a control character
     * other than a tab.
     */
    private static function quoted(#[SensitiveParameter] string $text, int &$at): ?string
    {
        if (preg_match('/\G((?:[^"\\\\]|\\\\.)*)"/su', $text, $found, 0, $at) !== 1) {
            return null;
        }
        $value = preg_replace('/\\\\(.)/su', '$1', $found[1]) ?? '';
        if (preg_match('/[^\P{Cc}\t]/u', $value) === 1) {
            return null;
        }
        $at += \strlen($found[0]);

        return $value;
    }
}
