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

    public function __construct()
    {
        $this->edge = new Pattern(self::NAME, self::PATTERN);
        $this->within = new Pattern(self::NAME, self::WITHIN);
        $this->header = new Pattern(self::NAME, self::HEADER);
        $this->body = new Pattern(self::NAME, self::BODY);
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
        $lastEnd = /* @infection-ignore-all */ -1;
        foreach ($edges as $at => [, , $begins]) {
            $lastEnd = $begins ? $lastEnd : $at;
        }
        // Where each edge starts, and the line's end after them: what a key may go on to.
        $starts = [...array_column($edges, 0), \strlen($line)];
        $found = [];
        $open = null;
        for ($at = 0; $at < \count($edges); ++$at) {
            [$start, $end, $begins] = $edges[$at];
            if (!$begins) {
                continue;
            }
            // An edge that begins a key is never the last that ends one.
            if (/* @infection-ignore-all */ $at < $lastEnd) {
                while ($edges[++$at][2]);
                $end = $edges[$at][1];
            } else {
                // The next edge bounds the look, so that a line of many is read once. A key
                // goes on to no dash, so it stops before that edge, and a bound past it reads
                // the same.
                $next = $starts[$at + /* @infection-ignore-all */ 1];
                $end += $this->goesOn(substr($line, $end, /* @infection-ignore-all */ $next - $end));
                $open = $end === \strlen($line) ? \count(self::words(substr($line, 0, $start))) : null;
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

    /** How much of `rest` goes on as the key before it. */
    private function goesOn(#[SensitiveParameter] string $rest): int
    {
        $found = $this->within->all($rest);

        return $found === null ? \strlen($rest) : \strlen((string) $found[0][0][0]);
    }

    /**
     * Where keys begin and end in `text`, with the dashes after each, and whether it is
     * a beginning. A text that cannot be read is one key that does not end.
     *
     * @return list<array{int, int, bool}>
     */
    private function edges(#[SensitiveParameter] string $text): array
    {
        $found = $this->edge->all($text);
        if ($found === null) {
            return [[0, \strlen($text), true]];
        }
        $edges = [];
        foreach ($found as [[$edge, $start], [$kind]]) {
            $end = $start + \strlen((string) $edge);
            foreach ([' BLOCK', '-----'] as $more) {
                $end += substr_compare($text, $more, $end, \strlen($more)) === 0 ? \strlen($more) : 0;
            }
            $edges[] = [$start, $end, $kind === 'BEGIN'];
        }

        return $edges;
    }

    /** @return list<string> */
    private static function words(#[SensitiveParameter] string $line): array
    {
        $words = preg_split('/[ \t]+/', $line, -1, PREG_SPLIT_NO_EMPTY);

        return $words === false ? [$line] : $words;
    }
}
