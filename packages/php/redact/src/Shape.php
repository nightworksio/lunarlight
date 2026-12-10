<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Lists;
use Lunarlight\Native\Redact\Shape as NativeShape;
use Lunarlight\Redact\Internal\KeyLines;
use Lunarlight\Redact\Internal\Pattern;
use Lunarlight\Redact\Internal\Syntax;
use SensitiveParameter;

/**
 * Text that only a credential is written as, as a pattern.
 *
 * The pattern is written without delimiters and flags. It is read within one line and
 * never across a line break or a marker, over bytes, with classes that are ASCII. (A
 * private key, which ships, is the one that goes on.) Its first group is what is
 * removed, so that what is around it stays readable; without a group, all of the match
 * is.
 *
 * A pattern keeps to what the Rust, PCRE and JavaScript engines read alike, and is refused,
 * as {@see InvalidRule} of kind `pattern`, where it does not:
 *
 * - characters, which are matched as their UTF-8 bytes;
 * - `.` for any byte but a line break, and `^` and `$` for the start and the end of the
 *   text, with no count after them;
 * - the escapes `\d`, `\w` and `\s` in their ASCII sense, `\t`, `\n`, `\v`, `\f`, `\r`,
 *   `\xHH`, and a backslash before an ASCII sign to mean the sign;
 * - classes `[…]` and `[^…]` of ASCII characters, ranges and those escapes, with no `[`
 *   within and no `&&`, `--` or `~~`;
 * - groups `(…)` and `(?:…)`, and `|` between alternatives;
 * - `*`, `+`, `?`, `{n}`, `{n,}` and `{n,m}`, each also with `?` after it.
 *
 * Refused are flags such as `(?i)`, look-around, back-references, named groups, `\b`, `\D`,
 * `\W`, `\S`, `\x{…}` and other escapes, a count of a count such as `a**`, `{,n}`, POSIX
 * classes, characters past ASCII within a class, groups more than 100 deep, a pattern that
 * makes more than 1 800 steps when its counts are written out, such as `(?:a{900}){3}`,
 * and one that is not UTF-8. A step is a byte or a class, an anchor, an alternative, and
 * what a count or a group that captures adds.
 *
 * A pattern that backtracks can need more steps than PCRE takes. A line it gives up on
 * is removed whole, because nobody knows what is in it.
 *
 * Where ext-lunarlight of this version is loaded, the extension reads the pattern, and the
 * code here compiles none until a redactor of this code asks for it.
 */
final readonly class Shape
{
    /** What a random value has and a word does not: a digit beside a letter, or
     * capitals inside it more than once. Once is how a product is spelled.
     *
     * @internal
     */
    public const string RANDOM = '[0-9][A-Za-z]|[A-Za-z][0-9]|[a-z][A-Z].*[a-z][A-Z]';

    /**
     * The shapes that ship: a name, a pattern, and for some a proof.
     *
     * Each is anchored on a prefix that only a credential carries, so an ordinary line
     * is never touched. Where the prefix is also written in prose or in a program's own
     * names (`Basic`, `sk_test_` at the end of `task_test_`), the proof is what tells a
     * random value from a word.
     *
     * They are the Rust crate's, and a test holds them to it. They read in linear time in
     * PCRE too, which goes back to try another way where Rust does not.
     *
     * @internal
     */
    public const array STANDARD = [
        // The one shape that goes on past its line. `KeyLines` reads it, and this is
        // where it begins.
        [KeyLines::NAME, KeyLines::PATTERN, null],
        // The header, as a line and as a pair in JSON or a dumped map. What follows the
        // scheme goes whatever it looks like.
        [
            'authorization',
            '[Aa][Uu][Tt][Hh][Oo][Rr][Ii][Zz][Aa][Tt][Ii][Oo][Nn][\]\\\\"\' \t]*[:=][>\[\\\\"\' \t]*'
                . '(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([^\x00-\x20"\'\\\\]+)',
            null,
        ],
        // Without the header's name, `Basic` and `bearer` are English words and what
        // follows is usually another one.
        [
            'scheme',
            '(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([A-Za-z0-9._~+/=|-]{8,})',
            self::RANDOM,
        ],
        // A connection string carries its password in front of the host, which no key
        // reaches. Up to the last `@` of the authority, because that is the one every
        // client splits on.
        ['login', '://([^\x00-\x20/?#:@"<>]*:[^\x00-\x20/?#"<>]+)@', null],
        // What an OAuth client is given for a token, and what signs a link. Both are
        // ordinary words outside a query or a form, so one of its signs is asked for.
        ['query', '[?&](?:[Cc]ode|[Ss]ig(?:nature)?)=([A-Za-z0-9._~%+/=*-]{16,})', self::RANDOM],
        ['query', '(?:code|sig(?:nature)?)=([A-Za-z0-9._~%+/*-]{16,}=*)&', self::RANDOM],
        [
            'netrc',
            'machine[ \t]+[^ \t]+[ \t]+login[ \t]+[^ \t]+[ \t]+password[ \t]+([^ \t"\'\\\\]+)',
            null,
        ],
        // A JWT: a header of JSON, so `eyJ`, and either a payload and a signature, or the four parts
        // of an encrypted one, whose encrypted key is empty where the key was agreed beforehand. The
        // longer is tried first, so that no part of an encrypted one is left showing.
        [
            'jwt',
            '(?:^|[^A-Za-z0-9_-]|\\\\[nrt]|%[0-9A-Fa-f]{2})'
                . '(eyJ[A-Za-z0-9_-]{10,}\.(?:[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+'
                . '|[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}))',
            null,
        ],
        ['github', 'gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}', null],
        ['gitlab', 'glpat-[A-Za-z0-9._-]{20,}', null],
        [
            'google',
            'ya29\.[A-Za-z0-9._-]{10,}|GOCSPX-[A-Za-z0-9_-]{10,}|AIza[A-Za-z0-9_-]{30,}',
            null,
        ],
        ['slack', 'xox[abeoprs]-[A-Za-z0-9-]{10,}', null],
        ['stripe', '(?:[rs]k_(?:live|test)|whsec)_[A-Za-z0-9+/=]{10,}', self::RANDOM],
        ['aws', 'A(?:KIA|SIA)[A-Z0-9]{16,}', '^A(?:KIA|SIA)[A-Z]*[0-9]'],
        // A signed token of `lunarlight-token`'s form. Its first part, `llt1`, is there for
        // scanners to find, and every part after it is held to the form, so a dotted name that
        // starts with it is left alone.
        [
            'lunarlight_token',
            'llt1\.[A-Za-z0-9_-]{1,64}\.[A-Za-z0-9_-]{1,64}\.(?:0|[1-9][0-9]{0,10})\.[1-9][0-9]{0,10}'
                . '\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{0,171}\.[A-Za-z0-9_-]{43,86}',
            null,
        ],
    ];

    /**
     * Whether what it finds may go on past its line.
     *
     * @internal
     */
    public bool $block;

    /** What it is matched by, unless the extension matches it. */
    private ?Pattern $reads;

    private ?Pattern $proves;

    private ?NativeShape $native;

    /**
     * The shape `name`, which is what a report calls it, matched by `pattern`.
     *
     * With a `proof`, it fires only where that is found in what would be removed. It is
     * the second look a pattern without look-ahead cannot take: `Basic` and eight
     * letters is a header in one line and `Basic subscription` in the next.
     *
     * @throws InvalidRule where a pattern cannot be read
     */
    public function __construct(
        public string $name,
        private string $pattern,
        private ?string $proof = null,
    ) {
        $this->block = $pattern === KeyLines::PATTERN;
        if (Extension::answers('redact')) {
            $this->native = new NativeShape($name, $pattern, $proof);
            $this->reads = $this->proves = null;

            return;
        }
        $this->native = null;
        $this->reads = new Pattern($name, Syntax::written($name, $pattern));
        $this->proves = $proof === null ? null : new Pattern($name, Syntax::written($name, $proof));
    }

    /**
     * The shapes that ship, for a list that adds to them or leaves some out.
     *
     * @return list<self>
     */
    public static function standard(): array
    {
        return Lists::map(static fn(#[SensitiveParameter] array $shape): self => new self(...$shape), self::STANDARD);
    }

    /**
     * This shape as the extension reads it, for a redactor of the extension.
     *
     * @internal
     */
    public function native(): NativeShape
    {
        return $this->native ?? new NativeShape($this->name, $this->pattern, $this->proof);
    }

    /**
     * This shape as the code here reads it, for a redactor of this code.
     *
     * @internal
     */
    public function own(): self
    {
        return $this->reads !== null
            ? $this
            : Extension::without(fn(): self => new self($this->name, $this->pattern, $this->proof));
    }

    /**
     * Where in `line` there is something to remove.
     *
     * @internal
     *
     * @return list<array{int, int}>
     */
    public function found(#[SensitiveParameter] string $line): array
    {
        $pattern = $this->reads;
        \assert($pattern !== null, 'a shape of the extension is never read here');
        $matches = $pattern->all($line);
        if ($matches === null) {
            return [[0, \strlen($line)]];
        }
        $found = [];
        foreach ($matches as $groups) {
            [$text, $start] = isset($groups[1][0]) ? $groups[1] : $groups[0];
            // The whole match is never null, only a group can be: this tells the type.
            $text = /* @infection-ignore-all equivalent: the whole match is text already */ (string) $text;
            if ($text !== '' && $this->proves?->in($text) !== false) {
                $found[] = [$start, $start + \strlen($text)];
            }
        }

        return $found;
    }
}
