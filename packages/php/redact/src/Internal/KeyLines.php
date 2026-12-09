<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use SensitiveParameter;

/**
 * A private key written over several lines.
 *
 * It is the one credential a pattern over a line cannot hold, and the one that must
 * not be left half removed. What is remembered from one line to the next is a single
 * number, so a stream forgets each line of a key as it goes, however long the key is
 * and whether or not its end ever comes.
 *
 * A key begins at the line that says so, or at a body that begins as only a private key's
 * does: one split over files or put together from strings has no such line. An end with no
 * beginning before it runs back over the lines of a body right above it, as far as
 * {@see self::RUN} of them.
 *
 * A key that is open is how many words stand before each of its lines, and
 * {@see self::UNTOLD} where it began in a line that was not read, until a line of it
 * tells.
 *
 * @internal
 */
final readonly class KeyLines
{
    /** The name of the shape. */
    public const string NAME = 'private_key';

    /**
     * Where a key begins or ends. Nothing two of them could share is in it, so the last
     * one is the same wherever a line is cut. A certificate and a public key open
     * otherwise.
     */
    public const string PATTERN = '-----(BEGIN|END) (?:[A-Z0-9]{1,16} ){0,2}PRIVATE KEY';

    /**
     * How far a key goes on in a line that it does not end in, as in a JSON string with
     * its breaks written `\n`: as long as it reads as a key.
     *
     * The groups are possessive, here and in the body, because what follows one never
     * needs back what it took, and PCRE would remember every turn of it.
     */
    public const string WITHIN = '^(?:\\\\+[nr/]|[A-Za-z0-9+/=]+|[ \t]+[A-Za-z0-9+/=]{40,}'
        . '|(?:Proc-Type|DEK-Info|Version|Comment): [^\\\\]*)*+[ \t]*';

    /**
     * Where a key's body begins with no line before it that says so. It is the start of what
     * DER writes for a private key: its first sequence and the version after it, in PKCS #8,
     * in PKCS #1 and in SEC 1, with the length of the sequence in one byte, in two or in
     * none; or OpenSSH's own name. A certificate and a public key begin otherwise, as no
     * version follows their first sequence. It begins a word, as Base64 is never cut within
     * one.
     */
    public const string BODY_START = '(?:^|[^A-Za-z0-9+/=])((?:MII[A-Za-z0-9+/]{3}IBA(?:D|A[JK])'
        . '|MI[GH][A-Za-z0-9+/]AgE(?:AM|BB)|M[A-Za-z0-9+/]{2}CAQ(?:Aw|EE)|b3BlbnNzaC1rZXktdjE)'
        . '[A-Za-z0-9+/=]*)';

    /**
     * The most lines an end with no beginning runs back over: the body of a key of 8192 bits
     * is a hundred.
     */
    public const int RUN = 128;

    /** The lines of a key that are not its body. */
    public const string HEADER = '(?:^|[ \t])(?:Proc-Type|DEK-Info|Version|Comment): ';

    /** A word of a key's body, which may be the end of a string in source code. */
    public const string BODY = '^["\']?[A-Za-z0-9+/=]+(?:\\\\+[nr])*+["\']?[,;\\\\]*$';

    /** What only a full line of a key's body is as long as. */
    public const int FULL = 40;

    /**
     * The most bytes an edge has, so the fewest that must be kept of a line for an edge
     * that is still arriving.
     */
    public const int LONGEST_EDGE = 22 + 2 * 17;

    public const int UNTOLD = -1;

    private Pattern $edge;
    private Pattern $within;
    private Pattern $header;
    private Pattern $body;
    private Pattern $bodyStart;

    public function __construct()
    {
        $this->edge = new Pattern(self::NAME, self::PATTERN);
        // `\G` in place of `^` holds the look to the place it starts at in the line.
        $this->within = new Pattern(self::NAME, '\G' . substr(self::WITHIN, 1));
        $this->header = new Pattern(self::NAME, self::HEADER);
        $this->body = new Pattern(self::NAME, self::BODY);
        $this->bodyStart = new Pattern(self::NAME, self::BODY_START);
    }

    /**
     * Where `line` has a private key that begins in it, and the last of them where the
     * line did not end it.
     *
     * The edges are found first and once. Looked for from each beginning, the end of a
     * key that has none would be looked for to the end of the line by every one of them.
     *
     * @return array{list<array{int, int}>, ?int}
     */
    public function found(#[SensitiveParameter] string $line): array
    {
        $edges = $this->edges($line);
        // Where no key ends, before every edge: any place before the first reads alike.
        $lastEnd = /* @infection-ignore-all equivalent: any place before the first edge reads alike */ -1;
        foreach ($edges as $at => [, , $begins]) {
            $lastEnd = $begins ? $lastEnd : $at;
        }
        // How far each key may go: to the next edge the line says is there. A body is no
        // bound, as the key before it may go on into it. Found from the end in one pass, so
        // that a line of many bodies is not looked along again for each of them.
        $bounds = [];
        $bound = \strlen($line);
        for ($at = \count($edges) - 1; $at >= 0; --$at) {
            $bounds[$at] = $bound;
            $bound = $edges[$at][3] ? $bound : $edges[$at][0];
        }
        $found = [];
        $open = null;
        // How far the key before goes: a body it goes on into is of that key, and one it
        // stops short of is a key of its own.
        $reached = 0;
        for ($at = 0; $at < \count($edges); ++$at) {
            [$start, $end, $begins, $bare] = $edges[$at];
            if (!$begins) {
                continue;
            }
            // An edge that begins a key is never the last that ends one.
            if (
                /* @infection-ignore-all equivalent: an edge that begins is never the last that ends */ $at < $lastEnd
            ) {
                while ($edges[++$at][2]);
                $end = $edges[$at][1];
            } elseif ($bare && $start < $reached) {
                continue;
            } else {
                $end = $this->goesOn($line, $end, $bounds[$at]);
                $open = $end === \strlen($line) ? \count(self::words(substr($line, 0, $start))) : null;
                $reached = $end;
            }
            $found[] = [$start, $end];
        }

        return [$found, $open];
    }

    /**
     * The key that is open after `text`, the end of a line that is too long to be read,
     * where `open` was before it.
     *
     * All that can be asked of such a line is whether a key began in it last or ended in
     * it last. Asking again of what is kept of it answers the same.
     */
    public function passed(#[SensitiveParameter] string $text, ?int $open): ?int
    {
        $edges = $this->edges($text);
        if ($edges === []) {
            return $open;
        }

        return $edges[array_key_last($edges)][2] ? self::UNTOLD : null;
    }

    /**
     * How much of `line` belongs to the key that is `open`: all of it and its break, or
     * up to where the key ends, or nothing where the key was cut short.
     *
     * @return array{?int, ?int} where the key ends in the line, and the key where it is
     *                           still open
     */
    public function read(#[SensitiveParameter] string $line, int $open): array
    {
        foreach ($this->edges($line) as [, $end, $begins]) {
            if (!$begins) {
                return [$end, null];
            }
        }
        $words = self::words($line);
        $count = \count($words);
        $last = $words[$count - 1] ?? '';
        if ($open === self::UNTOLD) {
            $open = $this->before($line, $last, $count) ?? self::UNTOLD;
        }
        $before = max(0, $open);
        // An encrypted key has an empty line in it, which a log writes as the words
        // before every line and nothing after them.
        $empty = $count === 0 || ($count === $before && $before > 1);
        $body = ($count === 1 || $count === $before + 1) && $this->body->in($last) !== false;
        $within = $empty || $body || $this->header->in($line) !== false;

        return [null, $within ? $open : null];
    }

    /**
     * Where the end of a key is in `line`, where it is the first edge there: a key that began
     * on a line above, or none did.
     *
     * @return ?array{int, int}
     */
    public function firstEnd(#[SensitiveParameter] string $line): ?array
    {
        $first = $this->edges($line)[0] ?? null;

        return $first === null || $first[2] ? null : [$first[0], $first[1]];
    }

    /**
     * Where the last word of `line` is, where the line can be one of a key's body with
     * `before` words in front of it, as in a log, or nothing.
     *
     * @return ?array{int, int}
     */
    public function body(#[SensitiveParameter] string $line, int $before): ?array
    {
        $end = \strlen(rtrim($line, Scan::SPACE));
        $start = $end - strcspn(strrev(substr($line, 0, $end)), Scan::SPACE);
        $count = self::count($line);
        $body = ($count === 1 || $count === $before + 1)
            && $this->body->in(substr($line, $start, $end - $start)) !== false;

        return $body ? [$start, $end] : null;
    }

    /**
     * Where the last word of `line` is, where the line can be one of a key's body with
     * whatever words in front of it.
     *
     * @return ?array{int, int}
     */
    public function mayBeBody(#[SensitiveParameter] string $line): ?array
    {
        return $this->body($line, max(0, self::count($line) - 1));
    }

    /** How many words `line` has. */
    public static function count(#[SensitiveParameter] string $line): int
    {
        return \count(self::words($line));
    }

    /**
     * How many words a log puts before `line`, where the line is one that can only be of
     * a key.
     */
    private function before(#[SensitiveParameter] string $line, #[SensitiveParameter] string $last, int $count): ?int
    {
        $header = $this->header->all($line)[0][0][1] ?? null;
        if ($header !== null) {
            return \count(self::words(substr($line, 0, $header)));
        }

        return \strlen($last) >= self::FULL && $this->body->in($last) !== false ? $count - 1 : null;
    }

    /**
     * Where the key before `from` in `line` stops going on, at `bound` at the most. The look
     * always finds a match, if only of nothing, unless it cannot be read, and then the key
     * goes on to the bound.
     *
     * The look starts at `from` in the whole line rather than in a copy of the part up to
     * the bound, as a line of many bodies would be copied again for each of them. The bound
     * is the dash an edge starts with, which a key goes on past only in a header, and a
     * header goes on to a backslash or the end of the line: where the look passes the bound,
     * it would have stopped there in the part.
     */
    private function goesOn(#[SensitiveParameter] string $line, int $from, int $bound): int
    {
        return min($this->within->reach($line, $from) ?? $bound, $bound);
    }

    /**
     * Where keys begin and end in `text`, with the dashes after each, whether it is a
     * beginning, and whether it is a body that begins that no line before it said would. A
     * text that cannot be read is one key that does not end.
     *
     * @return list<array{int, int, bool, bool}>
     */
    private function edges(#[SensitiveParameter] string $text): array
    {
        $found = $this->edge->all($text);
        $bodies = $this->bodyStart->all($text);
        if ($found === null || $bodies === null) {
            return [[0, \strlen($text), true, false]];
        }
        $all = [];
        foreach ($found as [[$edge, $start], [$kind]]) {
            $end = $start + \strlen((string) $edge);
            foreach ([' BLOCK', '-----'] as $more) {
                $end += substr_compare($text, $more, $end, \strlen($more)) === 0 ? \strlen($more) : 0;
            }
            $all[] = [$start, $end, $kind === 'BEGIN', false];
        }
        foreach ($bodies as [, [$body, $start]]) {
            $all[] = [$start, $start + \strlen((string) $body), true, true];
        }
        usort($all, static fn(array $one, array $other): int => $one[0] <=> $other[0]);

        return $all;
    }

    /** @return list<string> */
    private static function words(#[SensitiveParameter] string $line): array
    {
        $words = preg_split('/[ \t]+/', $line, -1, PREG_SPLIT_NO_EMPTY);

        return $words === false ? [$line] : $words;
    }
}
