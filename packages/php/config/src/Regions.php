<?php

declare(strict_types=1);

namespace Lunarlight\Config;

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
    /** @throws ConfigError `marks` where either is empty or holds a line end, or one starts the other */
    public function __construct(public string $opens, public string $closes, public string $note = '')
    {
        $apart = !str_starts_with($opens, $closes) && !str_starts_with($closes, $opens);
        if (trim($opens) === '' || trim($closes) === '' || Lines::breaks($opens . $closes . $note) || !$apart) {
            throw new ConfigError(Reason::Marks);
        }
    }

    /** The line that opens `owner`'s region. */
    public function opening(string $owner): string
    {
        return $this->opens . $owner . $this->note;
    }

    /** The line that closes `owner`'s region. */
    public function closing(string $owner): string
    {
        return $this->closes . $owner;
    }

    /** What `owner`'s region holds, where `text` has one intact. */
    public function within(#[SensitiveParameter] string $text, string $owner): ?string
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
        return array_map(static fn(array $found): string => $found[0], $this->found($text));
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
    public function without(#[SensitiveParameter] string $text, string $owner): ?string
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
     * Every region the file holds for that owner is taken out first, so there is only ever one.
     *
     * @throws ConfigError `line_break` where the owner holds a line end, `key` where it is empty, and
     *                     `body` where a line of the body starts as one of the marks
     */
    public function put(#[SensitiveParameter] string $text, string $owner, #[SensitiveParameter] string $body): string
    {
        if (Lines::breaks($owner)) {
            throw new ConfigError(Reason::LineBreak);
        }
        if ($owner === '') {
            throw new ConfigError(Reason::Key);
        }
        foreach (explode("\n", $body) as $line) {
            if (str_starts_with($line, $this->opens) || str_starts_with($line, $this->closes)) {
                throw new ConfigError(Reason::Body);
            }
        }
        $end = Lines::end($text);
        $written = $text;
        while (($without = $this->without($written, $owner)) !== null) {
            $written = $without;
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
     * `desired` with every region `onDisk` holds intact carried into it, in order.
     *
     * @throws ConfigError as {@see Regions::put()}, which a region read intact never is
     */
    public function carried(#[SensitiveParameter] string $onDisk, #[SensitiveParameter] string $desired): string
    {
        foreach ($this->found($onDisk) as [$owner, , , $body]) {
            $desired = $this->put($desired, $owner, $body);
        }

        return $desired;
    }

    /**
     * Every region in `text` whose two marks are both intact, in the order they stand: its owner,
     * where its lines start and end, and its body. An opening line is paired with the first closing
     * line after it that names the same owner.
     *
     * @return list<array{string, int, int, string}>
     */
    private function found(string $text): array
    {
        $found = [];
        $open = null;
        $at = 0;
        $lines = preg_split('/(?<=\n)/', $text);
        foreach ($lines === false ? [] : $lines as $line) {
            $next = $at + \strlen($line);
            $bare = preg_replace('/\r?\n$/D', '', $line) ?? $line;
            $owner = self::between($bare, $this->opens, $this->note);
            if ($owner !== null) {
                $open = [$owner, self::setApart($text, $at), $next];
            } elseif (str_starts_with($bare, $this->closes)) {
                $closed = substr($bare, \strlen($this->closes));
                if ($open !== null && $open[0] === $closed) {
                    $found[] = [$closed, $open[1], $next, substr($text, $open[2], $at - $open[2])];
                }
                $open = null;
            }
            $at = $next;
        }

        return $found;
    }

    /** What stands between `before` and `after` in `line`, where it starts and ends with them. */
    private static function between(string $line, string $before, string $after): ?string
    {
        if (!str_starts_with($line, $before)) {
            return null;
        }
        $rest = substr($line, \strlen($before));
        if ($after === '') {
            return $rest;
        }

        return str_ends_with($rest, $after) ? substr($rest, 0, -\strlen($after)) : null;
    }

    /** Where a region whose opening line starts at `at` starts: on the blank line before it, if any. */
    private static function setApart(string $text, int $at): int
    {
        $before = substr($text, 0, $at);
        $rest = str_ends_with($before, "\r\n") ? substr($before, 0, -2)
            : (str_ends_with($before, "\n") ? substr($before, 0, -1) : null);

        return $rest !== null && str_ends_with($rest, "\n") ? \strlen($rest) : $at;
    }
}
