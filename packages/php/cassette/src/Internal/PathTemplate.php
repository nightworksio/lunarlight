<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Cassette\NotATemplate;
use SensitiveParameter;

/**
 * A path template, such as `/channels/{id}/messages`, checked and matched against a path.
 *
 * It starts with `/`, and every character of it outside a parameter is one a path segment may
 * hold as it is (RFC 3986's `pchar` without `%`): letters and digits, `-._~`, `!$&'()*+,;=`,
 * `:` and `@`, and `/` between segments. So it holds no whitespace, no query, no fragment, no
 * backslash, no control character and no `%`: a URL reads `%2e` as `.`, and a value that needs
 * encoding is a parameter, never part of the template. No segment is `.` or `..`, and none is
 * empty but the last.
 *
 * Each parameter is written `{name}`, where the name is an ASCII letter or `_` followed by
 * ASCII letters, digits and `_`. Braces do not nest and are always closed, a name is there
 * once, and two parameters are parted by text, since where one would end and the next begin
 * cannot be told. A parameter may be a whole segment or part of one, as `/v1/{name}:cancel`.
 *
 * @internal
 */
final readonly class PathTemplate
{
    /** The most bytes of a template that are read. An endpoint's path is a few dozen. */
    public const int MOST_BYTES = 2048;

    /** What a segment holds as it is, besides letters and digits. */
    private const string HELD = "-._~!$&'()*+,;=:@";

    /** Every segment that is `.` or `..` to a URL, in lower case. */
    private const array DOTS = ['.', '%2e', '..', '.%2e', '%2e.', '%2e%2e'];

    /**
     * @param list<array{list<string>, list<string>}> $segments every segment after the leading
     *                                                          `/`: its texts and the names of
     *                                                          its parameters in turn, starting
     *                                                          and ending with a text that may
     *                                                          be empty
     */
    private function __construct(#[SensitiveParameter] private array $segments) {}

    /**
     * The template `text`, checked.
     *
     * @throws NotATemplate where the text breaks the rule of a template
     */
    public static function of(#[SensitiveParameter] string $text): self
    {
        if (\strlen($text) > self::MOST_BYTES) {
            throw new NotATemplate('too_long', 'the path template is longer than is read');
        }
        if (!str_starts_with($text, '/')) {
            throw new NotATemplate('relative', 'a path template starts with `/`');
        }
        $written = explode('/', substr($text, 1));
        $last = \count($written) - 1;
        $segments = [];
        $names = [];
        foreach ($written as $at => $segment) {
            if ($segment === '' && $at !== $last) {
                throw new NotATemplate('empty_segment', 'a path template holds no empty segment but the last');
            }
            if ($segment === '.' || $segment === '..') {
                throw new NotATemplate('dot_segment', 'a path template holds no `.` or `..` segment');
            }
            $read = self::segment($segment);
            if (array_intersect($read[1], $names) !== []) {
                throw self::repeated();
            }
            $names = [...$names, ...$read[1]];
            $segments[] = $read;
        }

        return new self($segments);
    }

    /** @return list<string> the names of the template's parameters, in the order they appear */
    public function parameters(): array
    {
        return array_merge(...array_column($this->segments, 1));
    }

    /**
     * The value of each parameter by its name, where `path` is one of the template's; null
     * where it is not.
     *
     * The path is the path alone, as a request writes it: a path with a `?` or a `#` is none of
     * the template's. It has as many segments as the template, each text of the template is in
     * it as written, and each parameter takes one character or more and no `/`. Where a segment
     * could be read more than one way, `{a}-{b}` of `x-y-z`, each parameter takes as little as
     * the rest of the segment lets it: `a` is `x` and `b` is `y-z`. A value is as the path
     * writes it, encoded. A path with a `.` or `..` segment, encoded or not, is none of the
     * template's, as the template has none.
     *
     * @return ?array<string, string>
     */
    public function matches(#[SensitiveParameter] string $path): ?array
    {
        if (strpbrk($path, '?#') !== false || !str_starts_with($path, '/')) {
            return null;
        }
        $parts = explode('/', substr($path, 1));
        if (\count($parts) !== \count($this->segments)) {
            return null;
        }
        $values = [];
        foreach ($parts as $at => $part) {
            if (\in_array(strtolower($part), self::DOTS, true)) {
                return null;
            }
            $read = self::read($this->segments[$at], $part);
            if ($read === null) {
                return null;
            }
            $values += $read;
        }

        return $values;
    }

    /**
     * The values `part` gives the parameters of a segment, or null where the part is not that
     * segment.
     *
     * Each parameter but the last takes the shortest run up to where the text after it is
     * first found: where some reading matches, this one does too, as a parameter that ends
     * earlier leaves the rest more room.
     *
     * @param array{list<string>, list<string>} $segment
     *
     * @return ?array<string, string>
     */
    private static function read(#[SensitiveParameter] array $segment, #[SensitiveParameter] string $part): ?array
    {
        [$texts, $names] = $segment;
        $first = $texts[0];
        if (!str_starts_with($part, $first)) {
            return null;
        }
        $rest = substr($part, \strlen($first));
        if ($names === []) {
            return $rest === '' ? [] : null;
        }
        $last = $texts[\count($texts) - 1];
        if (!str_ends_with($rest, $last)) {
            return null;
        }
        $rest = substr($rest, 0, \strlen($rest) - \strlen($last));
        $values = [];
        $final = array_pop($names);
        foreach ($names as $at => $name) {
            if ($rest === '') {
                return null;
            }
            $after = $texts[$at + 1];
            // One character at the least: the text after it is looked for past the first byte,
            // which is past the first character too, as that text is ASCII and no byte within
            // a character is.
            $found = strpos($rest, $after, 1);
            if ($found === false) {
                return null;
            }
            $values[$name] = substr($rest, 0, $found);
            $rest = substr($rest, $found + \strlen($after));
        }
        if ($rest === '') {
            return null;
        }
        $values[$final] = $rest;

        return $values;
    }

    /**
     * The texts and the parameters of a segment of a template.
     *
     * @return array{list<string>, list<string>}
     */
    private static function segment(#[SensitiveParameter] string $segment): array
    {
        $texts = [''];
        $names = [];
        $parameter = null;
        foreach (str_split($segment) as $character) {
            if ($parameter === null) {
                $text = \count($texts) - 1;
                if ($character === '{') {
                    if ($names !== [] && $texts[$text] === '') {
                        throw new NotATemplate('adjacent', 'two parameters are parted by text');
                    }
                    $parameter = '';
                } elseif ($character === '}') {
                    throw new NotATemplate('unopened', 'a `}` closes no parameter');
                } elseif (ctype_alnum($character) || str_contains(self::HELD, $character)) {
                    $texts[$text] .= $character;
                } else {
                    throw new NotATemplate(
                        'character',
                        'a path template holds, outside its parameters, only what a path segment holds as it is:'
                        . ' no whitespace, `?`, `#`, `%`, backslash or control character',
                    );
                }
            } elseif ($character === '{') {
                throw new NotATemplate('nested', 'parameters do not nest');
            } elseif ($character === '}') {
                if (preg_match('/^[A-Za-z_][A-Za-z0-9_]*$/D', $parameter) !== 1) {
                    throw new NotATemplate(
                        'name',
                        'a parameter is named by an ASCII letter or `_`, then ASCII letters, digits and `_`',
                    );
                }
                if (\in_array($parameter, $names, true)) {
                    throw self::repeated();
                }
                $names[] = $parameter;
                $texts[] = '';
                $parameter = null;
            } else {
                $parameter .= $character;
            }
        }
        if ($parameter !== null) {
            throw new NotATemplate('unclosed', 'a parameter is not closed with `}`');
        }

        return [$texts, $names];
    }

    private static function repeated(): NotATemplate
    {
        return new NotATemplate('repeated', 'a parameter is named once');
    }
}
