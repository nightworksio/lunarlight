<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * A Go regular expression, parsed as Go's `regexp/syntax` parses it with the flags
 * `regexp.Compile` gives it, and read as the Rust `regex` crate reads the expression the Rust
 * crate writes it as, so that it matches the same paths there and here.
 *
 * The two are both RE2's syntax and differ at the edges, and each part is read as Rust reads
 * what it is written as:
 *
 * - `\d`, `\s`, `\w` and `\b` are ASCII in Go, and a POSIX class such as `[:alpha:]` too;
 * - inside a class, Go reads `[`, `&&`, `--` and `~~` as characters;
 * - Go reads `\Q…\E`, octal escapes and a `{` that opens no repetition as the characters they
 *   stand for;
 * - Go refuses `a**`, `x{2}{3}`, `\<` and the flags `x`, `u` and `R`;
 * - Go repeats the item before flags set alone, as `a(?i)*`, and Rust is given them after the
 *   repetition, so a repetition after two such flags, or after an empty `\Q\E` after them,
 *   repeats nothing and is refused as Rust refuses it;
 * - Rust refuses a group whose name starts with a digit or is a name of an earlier one, and an
 *   expression nested deeper than 250, counted as Rust counts it.
 *
 * Case is ignored as Rust ignores it, by Unicode's simple case folding ({@see Folding}). What
 * this does not read is refused with a reason, never read another way: a Unicode class, `\pL`
 * or `\p{Greek}`, is refused, as its tables are not carried.
 *
 * @internal
 */
final class Go
{
    /** The most times Go lets a counted repetition repeat. */
    private const int MOST_REPEAT = 1000;

    /** How deep Rust lets an expression nest. */
    private const int MOST_NESTED = 250;

    /** The largest number Rust's counts hold, past which a count is that number. */
    private const int MOST_COUNT = 0xFFFF_FFFF;

    /** The POSIX classes Go reads inside a class, each as Rust reads it: ASCII. */
    private const array NAMED = [
        'alnum' => [[0x30, 0x39], [0x41, 0x5A], [0x61, 0x7A]],
        'alpha' => [[0x41, 0x5A], [0x61, 0x7A]],
        'ascii' => [[0x00, 0x7F]],
        'blank' => [[0x09, 0x09], [0x20, 0x20]],
        'cntrl' => [[0x00, 0x1F], [0x7F, 0x7F]],
        'digit' => [[0x30, 0x39]],
        'graph' => [[0x21, 0x7E]],
        'lower' => [[0x61, 0x7A]],
        'print' => [[0x20, 0x7E]],
        'punct' => [[0x21, 0x2F], [0x3A, 0x40], [0x5B, 0x60], [0x7B, 0x7E]],
        'space' => [[0x09, 0x0D], [0x20, 0x20]],
        'upper' => [[0x41, 0x5A]],
        'word' => [[0x30, 0x39], [0x41, 0x5A], [0x5F, 0x5F], [0x61, 0x7A]],
        'xdigit' => [[0x30, 0x39], [0x41, 0x46], [0x61, 0x66]],
    ];

    /**
     * Go's Perl classes, ASCII as Go reads them, each as the members Rust is given: `\d` is
     * `0-9`, `\s` five characters, `\w` four ranges.
     */
    private const array PERL = [
        'd' => [[0x30, 0x39]],
        's' => [[0x09, 0x09], [0x0A, 0x0A], [0x0C, 0x0C], [0x0D, 0x0D], [0x20, 0x20]],
        'w' => [[0x30, 0x39], [0x41, 0x5A], [0x61, 0x7A], [0x5F, 0x5F]],
    ];

    /** The flags Go reads, each with what it sets. */
    private const array FLAGS = ['i' => self::FOLDED, 'm' => self::LINES, 's' => self::NEWLINES, 'U' => 0];

    /** Case is ignored. */
    private const int FOLDED = 1;

    /** `^` and `$` are a line's start and end. */
    private const int LINES = 2;

    /** `.` takes `\n` too. */
    private const int NEWLINES = 4;

    /** Nothing to repeat: the start, `(` or `|`. */
    private const int NOTHING = 0;

    /** Something to repeat. */
    private const int ITEM = 1;

    /** A repetition, which Go refuses to repeat again. */
    private const int REPEAT = 2;

    private int $at = 0;

    /** How many groups are open. */
    private int $open = 0;

    /** What the expression so far ends with, which says whether a repetition may follow. */
    private int $last = self::NOTHING;

    /** Whether flags set alone are held: a repetition after them repeats the item before them. */
    private bool $held = false;

    /** The flags that are set. */
    private int $flags = 0;

    /** The innermost group that is open, or the whole expression where none is. */
    private Frame $frame;

    /** @var list<Frame> the groups the innermost is in, the whole expression first */
    private array $outer = [];

    /** @var array<string, true> the names of the groups so far */
    private array $names = [];

    /** What Rust refuses first in what Go reads, said where Go refuses nothing. */
    private ?string $rust = null;

    /** @param list<string> $characters */
    private function __construct(#[SensitiveParameter] private readonly array $characters)
    {
        $this->frame = new Frame(0);
    }

    /**
     * Go's `expression`, read as Rust reads the expression it is written as.
     *
     * @throws Refused what Go says is wrong with it, in Go's words, where Go refuses it; where it
     *                 holds a Unicode class, which is not read; and what Rust says, where Rust
     *                 refuses it
     */
    public static function read(#[SensitiveParameter] string $expression): Node
    {
        $parser = new self(Pcre::pieces('//u', $expression));
        $root = $parser->parsed();
        if ($parser->rust !== null) {
            throw new Refused($parser->rust);
        }
        if ($root->depth() > self::MOST_NESTED) {
            throw new Refused('exceed the maximum number of nested parentheses/brackets (' . self::MOST_NESTED . ')');
        }

        return $root;
    }

    private function parsed(): Node
    {
        while (($character = $this->characters[$this->at] ?? null) !== null) {
            if (!$this->repeats($character)) {
                $this->release();
            }
            match ($character) {
                '(' => $this->group(),
                '|' => $this->branch(),
                ')' => $this->close(),
                '^' => $this->item(Node::look($this->set(self::LINES) ? Program::LINE_START : Program::START)),
                '$' => $this->item(Node::look($this->set(self::LINES) ? Program::LINE_END : Program::END)),
                '.' => $this->item(Node::step(Test::any($this->set(self::NEWLINES)))),
                '[' => $this->class(),
                '*', '+', '?' => $this->repeat($this->at + 1),
                '{' => $this->brace(),
                '\\' => $this->escape(),
                default => $this->item($this->literal(Utf8::ord($character))),
            };
        }
        $this->release();
        if ($this->open > 0) {
            throw new Refused("missing closing ): `{$this->quoted(0, \count($this->characters))}`");
        }

        return $this->frame->node();
    }

    /** Whether the flag `flag` is set. */
    private function set(int $flag): bool
    {
        return ($this->flags & $flag) !== 0;
    }

    /** The characters from `from` to `to`, as Go quotes them in an error. */
    private function quoted(int $from, int $to): string
    {
        return implode('', \array_slice($this->characters, $from, max(min($to, \count($this->characters)) - $from, 0)));
    }

    /** Adds `node` to the branch that is open, and steps past what it is written with, to `to` or one character. */
    private function item(Node $node, ?int $to = null): void
    {
        $this->add($node);
        $this->last = self::ITEM;
        $this->at = $to ?? $this->at + 1;
    }

    private function add(Node $node): void
    {
        $this->frame->parts[] = $node;
    }

    /** The character `point`, of any case where case is ignored. */
    private function literal(int $point): Node
    {
        return Node::step(Test::character($point, $this->set(self::FOLDED)));
    }

    /**
     * Whether `character`, at the place read, starts a repetition.
     *
     * @throws Refused
     */
    private function repeats(#[SensitiveParameter] string $character): bool
    {
        return \in_array($character, ['*', '+', '?'], true) || ($character === '{' && $this->counted() !== null);
    }

    /** Writes the flags that are held. */
    private function release(): void
    {
        if ($this->held) {
            $this->add(Node::flags());
            $this->held = false;
        }
    }

    /** A `|`: the branch that is open ends, and another opens. */
    private function branch(): void
    {
        $this->frame->branches[] = $this->frame->parts;
        $this->frame->parts = [];
        $this->last = self::NOTHING;
        ++$this->at;
    }

    /**
     * A `)`: the group that is open closes, and its flags are set again as they were before it.
     *
     * @throws Refused
     */
    private function close(): void
    {
        if ($this->open === 0) {
            throw new Refused('unexpected ): `)`');
        }
        --$this->open;
        $closed = $this->frame;
        $this->frame = array_pop($this->outer) ?? new Frame(0);
        $this->flags = $closed->flags;
        $this->item(Node::group($closed->node()));
    }

    /** Opens a group, within which the flags `flags` are set. */
    private function open(int $flags, int $to): void
    {
        $this->outer[] = $this->frame;
        $this->frame = new Frame($this->flags);
        $this->flags = $flags;
        ++$this->open;
        $this->last = self::NOTHING;
        $this->at = $to;
    }

    /**
     * A `{`: a counted repetition, or a character.
     *
     * @throws Refused
     */
    private function brace(): void
    {
        $after = $this->counted();
        if ($after === null) {
            $this->item($this->literal(0x7B));
        } else {
            $this->repeat($after);
        }
    }

    /**
     * A repetition operator, from the place read up to `after`, and the `?` after it that makes
     * it lazy.
     *
     * @throws Refused
     */
    private function repeat(int $after): void
    {
        [$least, $most] = match ($this->characters[$this->at]) {
            '*' => [0, null],
            '+' => [1, null],
            '?' => [0, 1],
            default => \array_slice($this->count() ?? [0, null], 0, 2),
        };
        if (($this->characters[$after] ?? null) === '?') {
            ++$after;
        }
        $written = $this->quoted($this->at, $after);
        if ($this->last === self::REPEAT) {
            throw new Refused("invalid nested repetition operator: `{$written}`");
        }
        if ($this->last === self::NOTHING) {
            throw new Refused("missing argument to repetition operator: `{$written}`");
        }
        $repeated = array_pop($this->frame->parts);
        if ($repeated === null || $repeated->kind === Node::FLAGS) {
            // Rust is given the flags before the repetition, and repeats nothing.
            $this->rust ??= 'repetition operator missing expression';
        } else {
            $this->frame->parts[] = Node::repeat($repeated, $least, $most);
        }
        $this->last = self::REPEAT;
        $this->at = $after;
    }

    /**
     * Where a counted repetition at the place read, `{n}`, `{n,}` or `{n,m}`, ends, as Go's
     * `parseRepeat` reads one; null where the `{` opens none and is a character.
     *
     * @throws Refused where it repeats more than a thousand times, or its most is below its
     *                 least, which Go refuses
     */
    private function counted(): ?int
    {
        $count = $this->count();
        if ($count === null) {
            return null;
        }
        [$least, $most, $after] = $count;
        if ($least > self::MOST_REPEAT || ($most !== null && ($most > self::MOST_REPEAT || $most < $least))) {
            throw new Refused("invalid repeat count: `{$this->quoted($this->at, $after)}`");
        }

        return $after;
    }

    /**
     * A counted repetition's least, its most where it has one, and where it ends.
     *
     * @return ?array{int, ?int, int}
     */
    private function count(): ?array
    {
        $least = $this->integer($this->at + 1);
        if ($least === null) {
            return null;
        }
        [$least, $at] = $least;
        $most = $least;
        if (($this->characters[$at] ?? null) === ',') {
            ++$at;
            $most = null;
            if (($this->characters[$at] ?? null) !== '}') {
                $read = $this->integer($at);
                if ($read === null) {
                    return null;
                }
                [$most, $at] = $read;
            }
        }

        return ($this->characters[$at] ?? null) === '}' ? [$least, $most, $at + 1] : null;
    }

    /**
     * The decimal number at `at`, at most what Rust's counts hold, and where it ends; null where
     * there is none, or it starts with a `0` that is not all of it, as Go reads no leading zero.
     *
     * @return ?array{int, int}
     */
    private function integer(int $at): ?array
    {
        $digits = '';
        while (ctype_digit($this->characters[$at + \strlen($digits)] ?? '')) {
            $digits .= $this->characters[$at + \strlen($digits)];
        }
        if ($digits === '' || (\strlen($digits) > 1 && $digits[0] === '0')) {
            return null;
        }
        $value = 0;
        foreach (str_split($digits) as $digit) {
            $value = min($value * 10 + (int) $digit, self::MOST_COUNT);
        }

        return [$value, $at + \strlen($digits)];
    }

    /**
     * A `(`: a group, a named group, or flags.
     *
     * @throws Refused
     */
    private function group(): void
    {
        $from = $this->at;
        if (($this->characters[$from + 1] ?? null) !== '?') {
            $this->open($this->flags, $from + 1);

            return;
        }
        $third = $this->characters[$from + 2] ?? null;
        if ($third === 'P' && ($this->characters[$from + 3] ?? null) === '<') {
            $this->named($from + 4);
        } elseif ($third === '<') {
            $this->named($from + 3);
        } else {
            $this->flagged();
        }
    }

    /**
     * A named group, its name starting at `begin`.
     *
     * @throws Refused
     */
    private function named(int $begin): void
    {
        $length = array_search('>', \array_slice($this->characters, $begin), true);
        if ($length === false) {
            throw new Refused("invalid named capture: `{$this->quoted($this->at, \count($this->characters))}`");
        }
        $name = $this->quoted($begin, $begin + $length);
        $end = $begin + $length + 1;
        if (preg_match('/^[A-Za-z0-9_]+$/D', $name) !== 1) {
            throw new Refused("invalid named capture: `{$this->quoted($this->at, $end)}`");
        }
        if (ctype_digit($name[0])) {
            $this->rust ??= 'invalid capture group character';
        } elseif (isset($this->names[$name])) {
            $this->rust ??= 'duplicate capture group name';
        }
        $this->names[$name] = true;
        $this->open($this->flags, $end);
    }

    /**
     * Flags, `(?i)`, or a group that sets them, `(?i:…)`, as Go's `parsePerlFlags` reads them:
     * `i`, `m`, `s` and `U`, and after one `-` the flags to clear, at least one.
     *
     * @throws Refused
     */
    private function flagged(): void
    {
        $set = [];
        $cleared = [];
        $clearing = false;
        $flagged = false;
        $at = $this->at + 2;
        $character = null;
        for (; ; ++$at) {
            $character = $this->characters[$at] ?? null;
            if ($character !== null && isset(self::FLAGS[$character])) {
                if ($clearing) {
                    $cleared[$character] = true;
                } else {
                    $set[$character] = true;
                }
                $flagged = true;
            } elseif ($character === '-' && !$clearing) {
                $clearing = true;
                $flagged = false;
            } elseif (($character === ':' || $character === ')') && (!$clearing || $flagged)) {
                break;
            } else {
                throw new Refused("invalid or unsupported Perl syntax: `{$this->quoted($this->at, $at + 1)}`");
            }
        }
        $set = array_diff_key($set, $cleared);
        $flags = $this->flags;
        foreach (array_keys($set) as $flag) {
            $flags |= self::FLAGS[$flag];
        }
        foreach (array_keys($cleared) as $flag) {
            $flags &= ~self::FLAGS[$flag];
        }
        if ($character === ':') {
            $this->open($flags, $at + 1);

            return;
        }
        $this->held = $set !== [] || $cleared !== [];
        $this->flags = $flags;
        if ($this->last === self::REPEAT) {
            $this->last = self::ITEM;
        }
        $this->at = $at + 1;
    }

    /**
     * A `\` outside a class.
     *
     * @throws Refused
     */
    private function escape(): void
    {
        $from = $this->at;
        $after = $from + 2;
        $next = $this->characters[$from + 1] ?? null;
        match ($next) {
            'A' => $this->item(Node::look(Program::START), $after),
            'z' => $this->item(Node::look(Program::END), $after),
            // Rust is given `(?-u:\b)`: a group, one deeper.
            'b' => $this->item(Node::look(Program::WORD, 1), $after),
            'B' => $this->item(Node::look(Program::NOT_WORD, 1), $after),
            'C' => throw new Refused('invalid escape sequence: `\C`'),
            'Q' => $this->quote($after),
            'p', 'P' => throw new Refused(self::unicode($this->quoted($from, $after))),
            'd', 'D', 's', 'S', 'w', 'W' => $this->item(self::perl($next, $this->set(self::FOLDED)), $after),
            default => $this->escapedLiteral($from),
        };
    }

    /** `\Q…\E` from `from`: every character up to `\E`, or to the end, stands for itself. */
    private function quote(int $from): void
    {
        $at = $from;
        while (($character = $this->characters[$at] ?? null) !== null) {
            if ($character === '\\' && ($this->characters[$at + 1] ?? null) === 'E') {
                $at += 2;

                break;
            }
            $this->item($this->literal(Utf8::ord($character)), $at + 1);
            ++$at;
        }
        if ($this->last === self::REPEAT) {
            $this->last = self::ITEM;
        }
        $this->at = $at;
    }

    /**
     * The character the escape at `from` stands for, as an item.
     *
     * @throws Refused
     */
    private function escapedLiteral(int $from): void
    {
        [$point, $end] = $this->escaped($from);
        $this->item($this->literal($point), $end);
    }

    /**
     * The character the escape at `from` stands for, as Go's `parseEscape` reads one, and where
     * it ends.
     *
     * @return array{int, int}
     *
     * @throws Refused
     */
    private function escaped(int $from): array
    {
        $written = $this->characters[$from + 1] ?? null;
        if ($written === null) {
            throw new Refused('trailing backslash at end of expression: ``');
        }
        $at = $from + 2;
        $invalid = fn(int $to): Refused => new Refused("invalid escape sequence: `{$this->quoted($from, $to)}`");
        $octal = fn(int $at): ?int => preg_match('/^[0-7]$/D', $this->characters[$at] ?? '') === 1
            ? (int) $this->characters[$at] : null;
        if (preg_match('/^[0-7]$/D', $written) === 1) {
            if ($written !== '0' && $octal($at) === null) {
                throw $invalid($at);
            }
            $value = (int) $written;
            for ($digits = 0; $digits < 2 && ($digit = $octal($at)) !== null; ++$digits) {
                $value = $value * 8 + $digit;
                ++$at;
            }
        } elseif ($written === 'x') {
            $hex = $this->hex($at) ?? throw $invalid($at + 1);
            [$value, $at] = $hex;
        } elseif (isset(self::CONTROLS[$written])) {
            $value = self::CONTROLS[$written];
        } elseif (\strlen($written) === 1 && \ord($written) < 0x80 && !ctype_alnum($written)) {
            $value = \ord($written);
        } else {
            throw $invalid($at);
        }
        if ($value > 0x10FFFF || ($value >= 0xD800 && $value <= 0xDFFF)) {
            throw $invalid($at);
        }

        return [$value, $at];
    }

    /** The escapes of a control character Go reads, each with the character it stands for. */
    private const array CONTROLS = ['a' => 0x07, 'f' => 0x0C, 'n' => 0x0A, 'r' => 0x0D, 't' => 0x09, 'v' => 0x0B];

    /**
     * The hexadecimal escape after `\x` at `at`: two digits, or any number of them in braces, at
     * least one, at most `10FFFF`; and where it ends.
     *
     * @return ?array{int, int}
     */
    private function hex(int $at): ?array
    {
        if (($this->characters[$at] ?? null) !== '{') {
            $digits = ($this->characters[$at] ?? '') . ($this->characters[$at + 1] ?? '');

            return \strlen($digits) === 2 && ctype_xdigit($digits) ? [(int) hexdec($digits), $at + 2] : null;
        }
        $value = 0;
        for ($at = $at + 1, $digits = 0; ; ++$at, ++$digits) {
            $character = $this->characters[$at] ?? null;
            if ($character === '}') {
                return $digits > 0 ? [$value, $at + 1] : null;
            }
            if ($character === null || \strlen($character) !== 1 || !ctype_xdigit($character)) {
                return null;
            }
            $value = $value * 16 + (int) hexdec($character);
            if ($value > 0x10FFFF) {
                return null;
            }
        }
    }

    /**
     * A class from the place read, as Go's `parseClass` reads one, every member read as Rust
     * reads the escape it is given as.
     *
     * @throws Refused
     */
    private function class(): void
    {
        $from = $this->at;
        $at = $from + 1;
        $negated = ($this->characters[$at] ?? null) === '^';
        if ($negated) {
            ++$at;
        }
        $missing = fn(): Refused => new Refused("missing closing ]: `{$this->quoted($from, \count($this->characters))}`");
        $ranges = [];
        $nested = [];
        $items = 0;
        // How much deeper than the class a class among its members nests, as Rust counts it.
        $deeper = 0;
        for ($first = true; ; $first = false) {
            $character = $this->characters[$at] ?? throw $missing();
            if ($character === ']' && !$first) {
                break;
            }
            $next = $this->characters[$at + 1] ?? null;
            $end = $character === '[' && $next === ':' ? $this->namedClass($at) : null;
            if ($end !== null) {
                $name = $this->quoted($at + 2, $end - 2);
                $bare = ltrim($name, '^');
                if ($bare === $name) {
                    $ranges = [...$ranges, ...self::NAMED[$bare]];
                } else {
                    $nested[] = [true, self::NAMED[$bare]];
                }
                ++$items;
                $at = $end;

                continue;
            }
            if ($character === '\\' && ($next === 'p' || $next === 'P')) {
                throw new Refused(self::unicode($this->quoted($at, $at + 2)));
            }
            if ($character === '\\' && $next !== null && isset(self::PERL[strtolower($next)])) {
                $members = self::PERL[strtolower($next)];
                if (ctype_lower($next)) {
                    $ranges = [...$ranges, ...$members];
                    $items += \count($members);
                } else {
                    // Rust is given it as a class of its own, `[^0-9]`.
                    $nested[] = [true, $members];
                    $deeper = max($deeper, \count($members) > 1 ? 2 : 1);
                    ++$items;
                }
                $at += 2;

                continue;
            }
            [$low, $at] = $character === '\\' ? $this->escaped($at) : [Utf8::ord($character), $at + 1];
            $high = $low;
            $end = $this->characters[$at + 1] ?? null;
            if (($this->characters[$at] ?? null) === '-' && $end !== null && $end !== ']') {
                [$high, $after] = $end === '\\' ? $this->escaped($at + 1) : [Utf8::ord($end), $at + 2];
                if ($high < $low) {
                    throw new Refused("invalid character class range: `{$this->quoted($at - 1, $after)}`");
                }
                $at = $after;
            }
            $ranges[] = [$low, $high];
            ++$items;
        }
        // Rust nests a class one deeper than what holds it, a union of two members or more one
        // deeper again, and a class among its members as deep as a class on its own. A POSIX
        // class is a member that nests no deeper.
        $depth = 1 + ($items > 1 ? 1 : 0) + $deeper;
        $this->item(Node::step(Test::members($negated, $ranges, $nested, $this->set(self::FOLDED)), $depth), $at + 1);
    }

    /**
     * Where the POSIX class `[:name:]` at `at` ends; null where no `:]` closes it, and its `[` is
     * a member.
     *
     * @throws Refused where it names no class Go reads
     */
    private function namedClass(int $at): ?int
    {
        $rest = implode('', \array_slice($this->characters, $at + 2));
        $closes = strpos($rest, ':]');
        if ($closes === false) {
            return null;
        }
        $name = substr($rest, 0, $closes);
        $end = $at + 2 + \count(Pcre::pieces('//u', $name)) + 2;
        if (!isset(self::NAMED[ltrim($name, '^')]) || substr_count($name, '^') > 1) {
            throw new Refused("invalid character class range: `{$this->quoted($at, $end)}`");
        }

        return $end;
    }

    /** Why a Unicode class is not read. */
    private static function unicode(#[SensitiveParameter] string $written): string
    {
        return "Unicode classes are not read: `{$written}`";
    }

    /** The ASCII class of Go's Perl class `\group`, as it stands alone, of any case where `folded`. */
    private static function perl(#[SensitiveParameter] string $group, bool $folded): Node
    {
        $members = self::PERL[strtolower($group)];

        return Node::step(Test::members(ctype_upper($group), $members, [], $folded), \count($members) > 1 ? 2 : 1);
    }
}
