<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * The marks in what a message says: its markup, and the tags in its text, each as its kind
 * (`open`, `close` or `standalone`), its name and where it is.
 *
 * @internal
 */
final class Marks
{
    /** Tags that nothing closes. */
    private const array VOID = ['br', 'hr', 'img', 'input', 'wbr'];

    /** @var list<array{string, string, int, int}> */
    private array $found = [];

    /**
     * The tag whose `>` is still to come: its attributes may have values in them, as in
     * `<a href="{url}">`.
     *
     * @var ?array{string, string, int, int}
     */
    private ?array $within = null;

    /**
     * The marks of a pattern, without those of the variants within it.
     *
     * @param list<Text|Expression|Markup|Select> $pattern
     *
     * @return list<array{string, string, int, int}>
     */
    public static function of(#[SensitiveParameter] array $pattern): array
    {
        $marks = new self();
        foreach ($pattern as $part) {
            if ($part instanceof Text) {
                $marks->text($part);
            } elseif ($part instanceof Markup) {
                $marks->found[] = [$part->kind, $part->name, $part->start, $part->end];
            }
        }

        return $marks->found;
    }

    /**
     * The marks that open something nothing closes, or close what is not open.
     *
     * @param list<array{string, string, int, int}> $marks
     *
     * @return list<array{string, string, int, int}>
     */
    public static function unpaired(#[SensitiveParameter] array $marks): array
    {
        $open = [];
        $unpaired = [];
        foreach ($marks as $mark) {
            if ($mark[0] === 'open') {
                $open[] = $mark;
            } elseif ($mark[0] === 'close') {
                if ($open !== [] && $open[\count($open) - 1][1] === $mark[1]) {
                    array_pop($open);
                } else {
                    $unpaired[] = $mark;
                }
            }
        }

        return [...$unpaired, ...$open];
    }

    private function text(Text $text): void
    {
        $rest = $text->text;
        while (true) {
            if ($this->within !== null) {
                $close = strpos($rest, '>');
                if ($close === false) {
                    return;
                }
                $inside = substr($rest, 0, $close);
                $mark = $this->within;
                if (str_ends_with($inside, '/') || \in_array($mark[1], self::VOID, true)) {
                    $mark[0] = 'standalone';
                }
                $this->found[] = $mark;
                $this->within = null;
                $rest = substr($rest, $close + 1);
            }
            $open = strpos($rest, '<');
            if ($open === false) {
                return;
            }
            $rest = substr($rest, $open + 1);
            $this->within = self::tag($rest, $text);
        }
    }

    /**
     * The tag whose `<` is before `text`, if it is one.
     *
     * @return ?array{string, string, int, int}
     */
    private static function tag(#[SensitiveParameter] string $text, Text $part): ?array
    {
        $kind = 'open';
        if (str_starts_with($text, '/')) {
            [$kind, $text] = ['close', substr($text, 1)];
        }
        $name = substr($text, 0, strspn($text, 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-'));

        return preg_match('/^[A-Za-z]/', $name) === 1 ? [$kind, $name, $part->start, $part->end] : null;
    }
}
