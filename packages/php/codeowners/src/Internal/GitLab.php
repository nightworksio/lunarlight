<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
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

    /** What GitLab strips from both ends of a line: Ruby's `strip` takes a NUL as well. */
    private const string STRIPPED = self::SPACES . "\0";

    /** What a heading's approvals count may hold before its `]`. */
    private const string COUNTED = '0123456789' . self::SPACES;

    /** What a heading's default owners may be written with. */
    private const string DEFAULTS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789@_./-'
        . self::SPACES;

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
            $line = trim($written, self::STRIPPED);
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
                    self::keep($sections[$section], $entries, $skipped, $entry, $number);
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
            $kept = Lists::find(
                $sections,
                static fn(Kept $kept): bool => mb_strtolower($kept->name, 'UTF-8') === $lowered,
            );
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
            $count = ltrim($counted, self::COUNTED);
            if (str_starts_with($count, ']')) {
                // The number Ruby's `to_i` reads, as PHP's cast reads it: the leading spaces
                // skipped, then as many digits as follow. A number past what a count holds is
                // the most it holds.
                $approvals = min((int) $counted, self::MOST_APPROVALS);
                $after = substr($count, 1);
            }
        }
        $defaults = trim(substr($after, 0, strspn($after, self::DEFAULTS)), self::SPACES);
        $owners = \count(References::owners($defaults));
        if ($owners > $limits->mostOwners()) {
            return new Reason(Skip::TooManyOwners, $owners);
        }

        return [$name, $optional, $approvals, $defaults];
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
        // A line holds no `\n`, which is all `.` does not take.
        return preg_match('/\A(.*?)(?<!\\\\)[ \t\n\x0B\x0C\r]+(.*)\z/', $line, $parts) === 1
            ? [$parts[1], $parts[2]]
            : [$line, ''];
    }

    /**
     * The pattern GitLab keeps an entry by and matches a path with, as its `normalize_pattern`
     * writes it: a leading `\#` is `#`, a `\` before spaces is one space, a pattern not starting
     * with `/` is matched at any depth, so that `*` alone is every path, and one ending in `/`
     * takes everything within.
     */
    public static function normalized(#[SensitiveParameter] string $pattern): string
    {
        if (str_starts_with($pattern, '\#')) {
            $pattern = substr($pattern, 1);
        }
        $spaced = Pcre::replaced('/\\\\[ \t\n\x0B\x0C\r]+/', ' ', $pattern);
        $normal = str_starts_with($spaced, '/') ? $spaced : "/**/{$spaced}";

        return str_ends_with($normal, '/') ? "{$normal}**/*" : $normal;
    }

    /**
     * Keeps `entry` in its section, `kept`, in place of an entry of the same pattern before it,
     * which is then skipped as replaced. The replaced entry stays in the section's order, and is
     * passed over as it is gathered.
     *
     * @param list<array{Rule, list<Glob>|null}|null> $entries
     * @param list<Skipped> $skipped
     * @param array{string, Rule, list<Glob>|null} $entry
     */
    private static function keep(
        Kept $kept,
        #[SensitiveParameter]
        array &$entries,
        #[SensitiveParameter]
        array &$skipped,
        #[SensitiveParameter]
        array $entry,
        int $number,
    ): void {
        [$pattern, $rule, $matcher] = $entry;
        $at = \count($entries);
        $before = $kept->patterns[$pattern] ?? null;
        $kept->patterns[$pattern] = $at;
        if ($before !== null) {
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
            $order = [];
            foreach ($kept->order as $at) {
                if (isset($moved[$at])) {
                    $order[] = $moved[$at];
                }
            }
            $optional = $order !== [] && array_all($order, static fn(int $at): bool => $parts->rules[$at]->optional());
            $parts->sections[] = new Section($kept->name, $optional);
            $parts->sectioned[] = $order;
        }
        $skipped = Lists::sorted(
            $skipped,
            static fn(Skipped $one, Skipped $other): int => $one->line() <=> $other->line(),
        );
        $parts->skipped = $skipped;

        return $parts;
    }
}
