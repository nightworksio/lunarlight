<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use Lunarlight\Bytes\Lists;
use Lunarlight\Config\Internal\Lines;
use SensitiveParameter;

/**
 * The marks of a caller's regions in a file somebody else owns, as the Rust crate's `Regions` reads
 * and writes them.
 *
 * A region is marked out by a line before and a line after, both naming whose it is: the opening
 * line is `opens`, the owner and the note, and the closing line `closes` and the owner. Which lines
 * are the caller's is decided by finding both marks exactly as written; a region whose marks were
 * edited or removed is not found at all, so nothing is taken out. A line ends at `\n`, a `\r` before
 * which is part of its end, and a line a region adds takes the file's first line end.
 */
final readonly class Regions
{
    /**
     * The marks, and the bounds of the file {@see Regions::put()} and {@see Regions::carried()} read
     * and write.
     *
     * @throws ConfigError `marks` where either is empty or holds a line end, or one starts the other
     */
    public function __construct(
        #[SensitiveParameter]
        public string $opens,
        #[SensitiveParameter]
        public string $closes,
        #[SensitiveParameter]
        public string $note = '',
        public Limits $limits = new Limits(),
    ) {
        $apart = !str_starts_with($opens, $closes) && !str_starts_with($closes, $opens);
        $blank = Lines::trimmed($opens) === '' || Lines::trimmed($closes) === '';
        if ($blank || Lines::breaks($opens . $closes . $note) || !$apart) {
            throw new ConfigError(Reason::Marks);
        }
    }

    /** The line that opens `owner`'s region. */
    public function opening(#[SensitiveParameter] string $owner): string
    {
        return $this->opens . $owner . $this->note;
    }

    /** The line that closes `owner`'s region. */
    public function closing(#[SensitiveParameter] string $owner): string
    {
        return $this->closes . $owner;
    }

    /** What `owner`'s region holds, where `text` has one intact. */
    public function within(#[SensitiveParameter] string $text, #[SensitiveParameter] string $owner): ?string
    {
        foreach ($this->found($text) as [$found, , , $body]) {
            if ($found === $owner) {
                return $body;
            }
        }

        return null;
    }

    /**
     * The owner of every region `text` holds intact, in the order they stand.
     *
     * @return list<string>
     */
    public function owners(#[SensitiveParameter] string $text): array
    {
        return Lists::map(static fn(#[SensitiveParameter] array $found): string => $found[0], $this->found($text));
    }

    /** Whether `text` holds a line that opens a region, intact or not. */
    public function holds(#[SensitiveParameter] string $text): bool
    {
        foreach (explode("\n", $text) as $line) {
            if (str_starts_with($line, $this->opens)) {
                return true;
            }
        }

        return false;
    }

    /** `text` with `owner`'s region taken out, exactly the lines {@see Regions::put()} added. */
    public function without(#[SensitiveParameter] string $text, #[SensitiveParameter] string $owner): ?string
    {
        foreach ($this->found($text) as [$found, $start, $end]) {
            if ($found === $owner) {
                return substr($text, 0, $start) . substr($text, $end);
            }
        }

        return null;
    }

    /**
     * `text` with `owner`'s region holding `body`, set apart at the end of the file by a blank line.
     * Every region the file holds for that owner is taken out first, so there is only ever one: each
     * found intact, and each that taking one out leaves intact.
     *
     * @throws ConfigError `line_break` where the owner holds a line end, `key` where it is empty,
     *                     `body` where a line of the body starts as one of the marks, and
     *                     `too_large` and `too_many_lines` for a file past the limits, or one the
     *                     region would make so
     */
    public function put(
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        string $owner,
        #[SensitiveParameter]
        string $body,
    ): string {
        if (Lines::breaks($owner)) {
            throw new ConfigError(Reason::LineBreak);
        }
        if ($owner === '') {
            throw new ConfigError(Reason::Key);
        }
        Lines::of($text, $this->limits);
        $end = Lines::end($text);
        $written = $this->cleared($text, static fn(#[SensitiveParameter] string $named): bool => $named === $owner);
        $written = $this->appended($written, $owner, $body, $end);
        Lines::of($written, $this->limits);

        return $written;
    }

    /**
     * `written` with `owner`'s region holding `body` after it, set apart from what is above it by one
     * blank line, where anything is above it.
     *
     * @throws ConfigError `body` where a line of the body starts as one of the marks
     */
    private function appended(
        #[SensitiveParameter]
        string $written,
        #[SensitiveParameter]
        string $owner,
        #[SensitiveParameter]
        string $body,
        #[SensitiveParameter]
        string $end,
    ): string {
        foreach (explode("\n", $body) as $line) {
            if (str_starts_with($line, $this->opens) || str_starts_with($line, $this->closes)) {
                throw new ConfigError(Reason::Body);
            }
        }
        if ($written !== '') {
            $written .= (str_ends_with($written, "\n") ? '' : $end) . $end;
        }
        $written .= $this->opening($owner) . $end . $body;
        if ($body !== '' && !str_ends_with($body, "\n")) {
            $written .= $end;
        }

        return $written . $this->closing($owner) . $end;
    }

    /**
     * `desired` with every region `onDisk` holds intact carried into it, in order: every region of an
     * owner the file on disk has one of is taken out of `desired` first, in one pass, and each
     * owner's last region on disk is written at the end, in the order those stand, each set apart by
     * a blank line and written with the line end of `desired`'s first line.
     *
     * @throws ConfigError `too_large` and `too_many_lines` for either file past the limits, or one
     *                     the regions would make so, and `body` for a body read intact with a line
     *                     that starts as an opening mark without its note
     */
    public function carried(#[SensitiveParameter] string $onDisk, #[SensitiveParameter] string $desired): string
    {
        Lines::of($onDisk, $this->limits);
        Lines::of($desired, $this->limits);
        $found = $this->found($onDisk);
        $last = [];
        foreach ($found as $index => [$owner]) {
            $last[$owner] = $index;
        }
        $end = Lines::end($desired);
        $written = $this->cleared($desired, static fn(
            #[SensitiveParameter]
            string $named,
        ): bool => isset($last[$named]));
        foreach ($found as $index => [$owner, , , $body]) {
            if ($last[$owner] === $index) {
                $written = $this->appended($written, $owner, $body, $end);
            }
        }
        Lines::of($written, $this->limits);

        return $written;
    }

    /**
     * `text` with every region of an owner `owns` names taken out, in one pass, as the Rust crate
     * takes them out.
     *
     * Taking out the first region found and looking again until none is left gives this answer
     * too, as each region taken out is two marks with none between them, which no other region
     * taken out changes. So each mark kept is held on a stack: a closing line of such an owner takes
     * out the region that the opening line of that owner on top of the stack starts, and is kept
     * itself where any other mark is on top. What stands before a region's opening line, which says whether the
     * blank line before it goes with it, is what is kept by then.
     *
     * @param callable(string): bool $owns
     */
    private function cleared(#[SensitiveParameter] string $text, callable $owns): string
    {
        // The lines kept, whole, so that taking a region out takes lines off the end.
        $kept = [];
        // Each mark kept: the owner an opening line names, where `owns` names it, and the line its
        // region starts on, or null for any other mark.
        $marks = [];
        foreach (self::lines($text) as $line) {
            [$mark, $named] = $this->mark($line);
            if ($mark === 'opens') {
                $marks[] = $owns($named) ? [$named, self::setApartIn($kept)] : null;
            } elseif ($mark === 'closes') {
                $top = $marks === [] ? null : $marks[\count($marks) - 1];
                if ($top !== null && $top[0] === $named) {
                    array_pop($marks);
                    array_splice($kept, $top[1]);
                    continue;
                }
                $marks[] = null;
            }
            $kept[] = $line;
        }

        return implode('', $kept);
    }

    /**
     * The line of `kept` a region whose opening line comes next starts on: the blank line before it,
     * where {@see Regions::put()} set it apart with one, which a blank line that starts the file is
     * not.
     *
     * @param list<string> $kept
     */
    private static function setApartIn(#[SensitiveParameter] array $kept): int
    {
        $count = \count($kept);
        $blank = \in_array($kept[$count - 1] ?? '', ["\n", "\r\n"], true);

        return $blank && $count > 1 ? $count - 1 : $count;
    }

    /**
     * Every region in `text` whose two marks are both intact, in the order they stand: its owner,
     * where its lines start and end, and its body. An opening line pairs with the mark after it
     * alone: where that is a closing line that names the same owner, the two are a region. A closing
     * line ends what any opening line before it opened, whatever owner it names, and a second
     * opening line takes the first one's place.
     *
     * @return list<array{string, int, int, string}>
     */
    private function found(#[SensitiveParameter] string $text): array
    {
        $found = [];
        $open = null;
        $at = 0;
        foreach (self::lines($text) as $line) {
            $next = $at + \strlen($line);
            [$mark, $named] = $this->mark($line);
            if ($mark === 'opens') {
                $open = [$named, self::setApart($text, $at), $next];
            } elseif ($mark === 'closes') {
                if ($open !== null && $open[0] === $named) {
                    $found[] = [$named, $open[1], $next, substr($text, $open[2], $at - $open[2])];
                }
                $open = null;
            }
            $at = $next;
        }

        return $found;
    }

    /**
     * The lines of `text`, each with its line end.
     *
     * @return list<string>
     */
    private static function lines(#[SensitiveParameter] string $text): array
    {
        $lines = preg_split('/(?<=\n)/', $text, flags: PREG_SPLIT_NO_EMPTY);

        return $lines === false ? [] : $lines;
    }

    /**
     * The mark `line` is, `opens` or `closes`, its line end left out, and the owner it names; null
     * for both where it is no mark.
     *
     * @return array{?string, string}
     */
    private function mark(#[SensitiveParameter] string $line): array
    {
        $bare = preg_replace('/\r?\n$/D', '', $line) ?? $line;
        $owner = self::between($bare, $this->opens, $this->note);
        if ($owner !== null) {
            return ['opens', $owner];
        }

        return str_starts_with($bare, $this->closes) ? ['closes', substr($bare, \strlen($this->closes))] : [null, ''];
    }

    /** What stands between `before` and `after` in `line`, where it starts and ends with them. */
    private static function between(
        #[SensitiveParameter]
        string $line,
        #[SensitiveParameter]
        string $before,
        #[SensitiveParameter]
        string $after,
    ): ?string {
        if (!str_starts_with($line, $before)) {
            return null;
        }
        $rest = substr($line, \strlen($before));
        if ($after === '') {
            return $rest;
        }

        return str_ends_with($rest, $after) ? substr($rest, 0, -\strlen($after)) : null;
    }

    /**
     * Where a region whose opening line starts at `at` of `text` starts: on the blank line before it,
     * where {@see Regions::put()} set it apart with one. A blank line that starts the file is not one
     * put wrote. Only the bytes just before it are looked at.
     */
    private static function setApart(#[SensitiveParameter] string $text, int $at): int
    {
        $before = substr($text, max(0, $at - 3), min($at, 3));

        return match (true) {
            str_ends_with($before, "\n\r\n") => $at - 2,
            str_ends_with($before, "\n\n") => $at - 1,
            default => $at,
        };
    }
}
