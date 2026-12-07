<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Codeowners\Limits;
use Lunarlight\Codeowners\Reason;
use Lunarlight\Codeowners\Rule;
use Lunarlight\Codeowners\Section;
use Lunarlight\Codeowners\Skip;
use Lunarlight\Codeowners\Skipped;
use Lunarlight\Glob\Glob;
use Lunarlight\Glob\GlobError;
use Lunarlight\Glob\Options;
use SensitiveParameter;

/**
 * A file as GitLab reads it.
 *
 * GitLab reads each line as its `Gitlab::CodeOwners::File` does: a heading opens a section, an
 * entry is a pattern and the owners after it, each section keeps one entry for each pattern, and
 * its patterns are matched by Ruby's `File.fnmatch`, which {@see Fnmatch} turns into a glob.
 *
 * @internal
 */
final class GitLab
{
    /** GitLab's name for the section before any heading. */
    private const string DEFAULT = 'codeowners';

    /** The characters Ruby's `\s` takes, which GitLab splits an entry and reads a heading by. */
    private const string SPACES = " \t\n\x0B\x0C\r";

    /** The most approvals a heading's count holds, past which it is that number. */
    private const int MOST_APPROVALS = 0xFFFF_FFFF;

    /** `text`, which is UTF-8, read as GitLab reads it. */
    public static function read(#[SensitiveParameter] string $text, Limits $limits): Parts
    {
        // Each entry as it is read, its rule and its matcher, until a later one replaces it.
        $entries = [];
        $skipped = [];
        $sections = [new Kept(self::DEFAULT)];
        $section = 0;
        $heading = [self::DEFAULT, false, 0, ''];
        foreach (Lines::of($text) as $at => $written) {
            $number = $at + 1;
            if (\strlen($written) > $limits->mostLineBytes()) {
                $skipped[] = new Skipped($number, new Reason(Skip::TooLong, \strlen($written)));

                continue;
            }
            $line = trim($written, self::SPACES . "\0");
            if (Lines::blank($line) || str_starts_with($line, '#')) {
                continue;
            }
            $headed = self::headed($line, $limits);
            if ($headed instanceof Reason) {
                $skipped[] = new Skipped($number, $headed);
            } elseif ($headed !== null) {
                $section = self::named($sections, $headed[0]);
                $heading = $headed;
            } else {
                $entry = self::entry($line, $number, $heading, $section, $limits);
                if ($entry instanceof Reason) {
                    $skipped[] = new Skipped($number, $entry);
                } else {
                    self::keep($sections, $entries, $skipped, $entry, $number);
                }
            }
        }

        return self::gathered($sections, $entries, $skipped);
    }

    /**
     * The section a heading of `name` opens, by its index, added where GitLab adds one.
     *
     * GitLab finds a section by its name ignoring case, but only once a heading has added a
     * section: while the default section is the last one added, a heading's name is taken as
     * written, so `[CODEOWNERS]` first opens a section of its own, and `[codeowners]` goes on
     * with the default one.
     *
     * @param non-empty-list<Kept> $sections
     */
    private static function named(#[SensitiveParameter] array &$sections, string $name): int
    {
        $found = $name;
        if ($sections[\count($sections) - 1]->name !== self::DEFAULT) {
            $lowered = mb_strtolower($name, 'UTF-8');
            $kept = array_find($sections, static fn(Kept $kept): bool => mb_strtolower($kept->name, 'UTF-8') === $lowered);
            $found = $kept === null ? $name : $kept->name;
        }
        foreach ($sections as $at => $kept) {
            if ($kept->name === $found) {
                return $at;
            }
        }
        $sections[] = new Kept($found);

        return \count($sections) - 1;
    }

    /**
     * The heading `line` writes, read as GitLab's `SectionParser::HEADER_REGEX` reads one:
     * `[Name]`, or `^[Name]` for an optional section, the name running to the first `]`; then an
     * approvals count in brackets, only where it holds digits and spaces alone; then default
     * owners, as far as `@`, letters, digits, `_`, `.`, `-`, `/` and spaces run, the rest of the
     * line unread. Its name, whether it is optional, its approvals and its default owners; null
     * where the line does not start as a heading does; and why it is skipped where its name never
     * closes, which GitLab reads as nothing, or it names more default owners than are read.
     *
     * @return Reason|array{string, bool, int, string}|null
     */
    public static function headed(#[SensitiveParameter] string $line, Limits $limits): Reason|array|null
    {
        $optional = str_starts_with($line, '^[');
        if (!$optional && !str_starts_with($line, '[')) {
            return null;
        }
        $opened = substr($line, $optional ? 2 : 1);
        $closes = strpos($opened, ']');
        if ($closes === false) {
            return new Reason(Skip::UnclosedHeading);
        }
        $name = substr($opened, 0, $closes);
        $after = substr($opened, $closes + 1);
        $approvals = 0;
        if (str_starts_with($after, '[')) {
            $counted = substr($after, 1);
            $count = ltrim($counted, '0123456789' . self::SPACES);
            if (str_starts_with($count, ']')) {
                $approvals = self::number(substr($counted, 0, \strlen($counted) - \strlen($count)));
                $after = substr($count, 1);
            }
        }
        preg_match('~^[A-Za-z0-9@_./ \t\n\x0B\x0C\r-]*~', $after, $defaults);
        $defaults = trim($defaults[0] ?? '', self::SPACES . "\0");
        $owners = \count(References::owners($defaults));
        if ($owners > $limits->mostOwners()) {
            return new Reason(Skip::TooManyOwners, $owners);
        }

        return [$name, $optional, $approvals, $defaults];
    }

    /**
     * The number Ruby's `to_i` reads at the start of `written`: its leading spaces skipped, then
     * as many digits as follow, 0 where none do. A number past what a count holds is the most it
     * holds.
     */
    private static function number(#[SensitiveParameter] string $written): int
    {
        preg_match('/^[0-9]*/', ltrim($written, self::SPACES), $digits);
        $number = 0;
        foreach (str_split($digits[0] ?? '') as $digit) {
            $number = min($number * 10 + (int) $digit, self::MOST_APPROVALS);
        }

        return $number;
    }

    /**
     * The entry `line` writes under `heading`, read as GitLab's `extract_entry_info` reads one:
     * the pattern runs to the first space no `\` stands before, and the owners are the rest of
     * the line, or the heading's where the rest is blank. A `!` first makes it an exemption,
     * which names no owner. The pattern GitLab keeps it by, its rule and its matcher.
     *
     * @param array{string, bool, int, string} $heading
     *
     * @return Reason|array{string, Rule, list<Glob>|null}
     */
    private static function entry(
        #[SensitiveParameter]
        string $line,
        int $number,
        #[SensitiveParameter]
        array $heading,
        int $section,
        Limits $limits,
    ): Reason|array {
        [$pattern, $rest] = self::split($line);
        $negated = str_starts_with($pattern, '!');
        if ($negated) {
            $pattern = substr($pattern, 1);
        }
        $owners = [];
        if (!$negated) {
            // Counted as found, not as words: one word can name several owners, as `@a/@b`
            // names a group and an email.
            $owners = References::owners(Lines::blank($rest) ? $heading[3] : $rest);
            if (\count($owners) > $limits->mostOwners()) {
                return new Reason(Skip::TooManyOwners, \count($owners));
            }
        }
        $normal = self::normalized($pattern);
        $glob = Fnmatch::glob($normal);
        $matcher = null;
        if ($glob !== null) {
            try {
                $matcher = [Glob::with($glob, Options::new()->classes(true)->escapes(true))];
            } catch (GlobError) {
                return new Reason(Skip::PatternTooLong);
            }
        }

        return [$normal, new Rule($number, $pattern, $negated, $owners, $section, $heading[1], $heading[2]), $matcher];
    }

    /**
     * `line` parted at its first run of spaces that no `\` stands before: the pattern before it,
     * and the rest after it, empty where there is none.
     *
     * @return array{string, string}
     */
    public static function split(#[SensitiveParameter] string $line): array
    {
        for ($at = 0; $at < \strlen($line); ++$at) {
            if (str_contains(self::SPACES, $line[$at]) && ($at === 0 || $line[$at - 1] !== '\\')) {
                return [substr($line, 0, $at), ltrim(substr($line, $at), self::SPACES)];
            }
        }

        return [$line, ''];
    }

    /**
     * The pattern GitLab keeps an entry by and matches a path with, as its `normalize_pattern`
     * writes it: `*` alone is every path, a leading `\#` is `#`, a `\` before spaces is one space,
     * a pattern not starting with `/` is matched at any depth, and one ending in `/` takes
     * everything within.
     */
    public static function normalized(#[SensitiveParameter] string $pattern): string
    {
        if ($pattern === '*') {
            return '/**/*';
        }
        if (str_starts_with($pattern, '\#')) {
            $pattern = substr($pattern, 1);
        }
        $spaced = (string) preg_replace('/\\\\[ \t\n\x0B\x0C\r]+/', ' ', $pattern);
        $normal = str_starts_with($spaced, '/') ? $spaced : "/**/{$spaced}";

        return str_ends_with($normal, '/') ? "{$normal}**/*" : $normal;
    }

    /**
     * Keeps `entry` in its section, in place of an entry of the same pattern before it, which is
     * then skipped as replaced.
     *
     * @param non-empty-list<Kept> $sections
     * @param list<array{Rule, list<Glob>|null}|null> $entries
     * @param list<Skipped> $skipped
     * @param array{string, Rule, list<Glob>|null} $entry
     */
    private static function keep(
        #[SensitiveParameter]
        array $sections,
        #[SensitiveParameter]
        array &$entries,
        #[SensitiveParameter]
        array &$skipped,
        #[SensitiveParameter]
        array $entry,
        int $number,
    ): void {
        [$pattern, $rule, $matcher] = $entry;
        // An entry's section is one the reader opened before it, so it is there.
        $kept = $sections[$rule->section() ?? 0];
        $at = \count($entries);
        $before = $kept->patterns[$pattern] ?? null;
        $kept->patterns[$pattern] = $at;
        if ($before !== null) {
            $kept->order = array_values(array_filter($kept->order, static fn(int $entry): bool => $entry !== $before));
            $replaced = $entries[$before];
            if ($replaced !== null) {
                $skipped[] = new Skipped($replaced[0]->line(), new Reason(Skip::Replaced, $number));
                $entries[$before] = null;
            }
        }
        $kept->order[] = $at;
        $entries[] = [$rule, $matcher];
    }

    /**
     * The parts of a file whose `sections` and `entries` are read: the entries no later one
     * replaced, in the file's order, and the skipped lines in the file's order.
     *
     * @param non-empty-list<Kept> $sections
     * @param list<array{Rule, list<Glob>|null}|null> $entries
     * @param list<Skipped> $skipped
     */
    private static function gathered(
        #[SensitiveParameter]
        array $sections,
        #[SensitiveParameter]
        array $entries,
        #[SensitiveParameter]
        array $skipped,
    ): Parts {
        $parts = new Parts();
        $moved = [];
        foreach ($entries as $at => $entry) {
            if ($entry !== null) {
                $moved[$at] = \count($parts->rules);
                [$parts->rules[], $parts->matchers[]] = $entry;
            }
        }
        foreach ($sections as $kept) {
            $order = array_values(array_map(static fn(int $at): int => $moved[$at], array_filter($kept->order, static fn(int $at): bool => isset($moved[$at]))));
            $optional = $order !== [] && array_all($order, static fn(int $at): bool => $parts->rules[$at]->optional());
            $parts->sections[] = new Section($kept->name, $optional);
            $parts->sectioned[] = $order;
        }
        usort($skipped, static fn(Skipped $one, Skipped $other): int => $one->line() <=> $other->line());
        $parts->skipped = $skipped;

        return $parts;
    }
}
