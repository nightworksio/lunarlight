<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use Lunarlight\Yaml\Internal\Found;
use Lunarlight\Yaml\Internal\Spell;
use Lunarlight\Yaml\Internal\Walker;
use SensitiveParameter;

/**
 * A scalar set at a path, with every other byte of the text as it was, as the Rust crate's `edit`
 * sets one.
 *
 * A file of settings that a person keeps by hand says why each setting is what it is in the
 * comments around it. A writer that reads the values and writes them out again loses every
 * comment, every blank line and the order the author chose, so a program that changes one setting
 * in a file someone else owns changes the bytes of that one value and no others.
 *
 * A path is a list of steps. A step names a key of a mapping, or, where the value is a sequence,
 * the item at an index written in decimal digits, from 0, without a leading zero. The empty path
 * names the document's own value. A value is `null`, a boolean, an integer or text; text is written
 * so that it reads back as that text, in the style of the value it replaces where that style holds
 * it. A value that already says what the new one says, however it is written, is left as it is.
 */
final class Edit
{
    /** How far a mapping made on the way is indented, where the text does not say. */
    private const int STEP = 2;

    /**
     * `text` with the scalar `path` names written as `value`.
     *
     * @param list<string> $path
     *
     * @throws YamlError whatever {@see Yaml::read()} refuses the text for; `no_path` where a key or
     *                   an index on the path is not there, `mismatch` where the path steps into a
     *                   scalar or names an item by what is no index, `not_scalar` where it names a
     *                   sequence or a mapping, and `shared` where it reaches its value through an
     *                   alias or an anchor; and the bounds over the text that would be written
     */
    public static function set(
        #[SensitiveParameter]
        string $text,
        array $path,
        #[SensitiveParameter]
        bool|int|string|null $value,
        Limits $limits = new Limits(),
    ): string {
        return self::edit($text, $path, $value, $limits, false);
    }

    /**
     * `text` with the scalar `path` names written as `value`, as {@see Edit::set()} writes it, and
     * with the keys on the way that a block mapping does not have added, each in a line of its
     * own after the mapping's last member, at the column of its keys. A text that holds no
     * document is an empty mapping.
     *
     * @param list<string> $path
     *
     * @throws YamlError as {@see Edit::set()}, but for a key that is not there; `flow` where the
     *                   key would be added to a flow mapping, and `no_path` where an index is not
     *                   there
     */
    public static function put(
        #[SensitiveParameter]
        string $text,
        array $path,
        #[SensitiveParameter]
        bool|int|string|null $value,
        Limits $limits = new Limits(),
    ): string {
        return self::edit($text, $path, $value, $limits, true);
    }

    /**
     * @param list<string> $path
     *
     * @throws YamlError
     */
    private static function edit(
        #[SensitiveParameter]
        string $text,
        array $path,
        #[SensitiveParameter]
        bool|int|string|null $value,
        Limits $limits,
        bool $adds,
    ): string {
        try {
            Yaml::read($text, $limits);
            $reserved = self::reserved($text);
            if ($reserved !== null) {
                throw new YamlError(Reason::Syntax, $text, $reserved);
            }
            $found = new Walker($text, $path)->walk();
            $written = match (true) {
                $found->scalar => self::replaced($text, $found, $value),
                $adds && $found->place => self::added(
                    $text,
                    $found->column,
                    $found->step,
                    $found->end,
                    \array_slice($path, $found->depth),
                    $value,
                ),
                default => throw new YamlError(
                    $adds && $found->mapping ? Reason::Flow : Reason::NoPath,
                    $text,
                    $found->start,
                ),
            };
        } catch (YamlError $error) {
            if (!$adds || $error->reason !== Reason::Empty || $path === []) {
                throw $error;
            }
            $written = self::added($text, 0, self::STEP, \strlen($text), $path, $value);
        }
        Yaml::read($written, $limits);

        return $written;
    }

    /**
     * `text` with the target written as `value`, or as it is where it says the same already.
     *
     * @throws YamlError `no_path` for a value written as nothing that no new value has a place after:
     *                   one whose key has no `:` after it, as `? a` and `{a}` are written, or one that
     *                   stands at the start of a line, as the value of a document that says nothing
     */
    private static function replaced(string $text, Found $target, bool|int|string|null $value): string
    {
        if (self::says($target, $value)) {
            return $text;
        }
        $spelled = Spell::scalar($value, $target->style, $target->flow);
        [$start, $end] = [$target->start, $target->end];
        if ($target->text === '' && $target->style === 'plain') {
            // A value written as nothing stands just after its key, before the `:`, so it is
            // written after the `:`, a space before it.
            $blank = strspn($text, " \t", $start);
            $colon = ($text[$start + $blank] ?? '') === ':';
            if ($target->member && !$colon) {
                throw new YamlError(Reason::NoPath, $text, $target->start);
            }
            $start = $target->member ? $start + $blank + 1 : self::afterDash($text, $start);
            $before = substr($text, 0, $start ?? 0);
            if ($start === null || str_ends_with($before, "\n") || str_ends_with($before, "\r")) {
                throw new YamlError(Reason::NoPath, $text, $target->start);
            }
            // A space parts it from what stands before it and from a comment straight after it.
            $lead = str_ends_with($before, ' ') || str_ends_with($before, "\t") ? '' : ' ';
            $trail = strpbrk($text[$start] ?? ' ', " \t\n\r,]}") === false ? ' ' : '';
            [$end, $spelled] = [$start, $lead . $spelled . $trail];
        }

        return substr($text, 0, $start) . $spelled . substr($text, $end);
    }

    /**
     * Where an item written as nothing at `start` is written: there, or, where a comment stands before
     * `start` on its line, straight after the item's `-`; null where there is a comment and no `-`.
     */
    private static function afterDash(string $text, int $start): ?int
    {
        $before = substr($text, 0, $start);
        $line = max((int) strrpos("\n" . $before, "\n"), (int) strrpos("\n" . $before, "\r"));
        $onLine = substr($before, $line);
        $hash = strpos($onLine, '#');
        if ($hash === false) {
            return $start;
        }
        $dash = strrpos(substr($onLine, 0, $hash), '-');

        return $dash === false ? null : $line + $dash + 1;
    }

    /**
     * Where a reserved directive, any but `%YAML` and `%TAG`, holds a character beyond ASCII. The
     * parser counts the rest of such a line in bytes where it counts characters everywhere else, so
     * no place after it can be told, and a text with one is not edited.
     */
    private static function reserved(string $text): ?int
    {
        $at = 0;
        $lines = preg_split('/(?<=\n)/', $text);
        foreach ($lines === false ? [] : $lines as $line) {
            $name = preg_match('/^%([^ \t\r\n]*)/', $line, $found) === 1 ? $found[1] : null;
            if ($name !== null && $name !== 'YAML' && $name !== 'TAG' && preg_match('/[\x80-\xFF]/', $line) === 1) {
                return $at;
            }
            $at += \strlen($line);
        }

        return null;
    }

    /** Whether the target already says what `value` says. */
    private static function says(Found $target, bool|int|string|null $value): bool
    {
        $held = Internal\Scalar::held(
            $target->text,
            $target->style === 'plain' ? Internal\Style::Plain : Internal\Style::Quoted,
        );

        return match (true) {
            $value === null => $held === ['null', null],
            \is_bool($value) => $held === ['bool', $value],
            \is_int($value) => $held === ['integer', $value],
            default => $held === ['string', $value],
        };
    }

    /**
     * `text` with the keys of `path` added after the line `end` is on, at `column`, each a mapping
     * within the one before but the last, which holds `value`.
     *
     * @param list<string> $path
     */
    private static function added(
        #[SensitiveParameter]
        string $text,
        int $column,
        int $step,
        int $end,
        array $path,
        #[SensitiveParameter]
        bool|int|string|null $value,
    ): string {
        $break = Walker::lineEnd($text);
        $at = Walker::afterLine($text, $end);
        $lines = '';
        if ($at === \strlen($text) && $text !== '' && !str_ends_with($text, "\n") && !str_ends_with($text, "\r")) {
            $lines .= $break;
        }
        $indent = $column;
        foreach ($path as $number => $name) {
            $lines .= str_repeat(' ', $indent) . Spell::key($name) . ':';
            if ($number === \count($path) - 1) {
                $lines .= ' ' . Spell::scalar($value, null, false);
            }
            $lines .= $break;
            $indent += $step;
        }

        return substr($text, 0, $at) . $lines . substr($text, $at);
    }
}
