<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use Lunarlight\Redact\Internal\KeyLines;
use Lunarlight\Redact\Internal\Pattern;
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
 * A pattern that backtracks can need more steps than PCRE takes. A line it gives up on
 * is removed whole, because nobody knows what is in it.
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
     * They are the Rust crate's, and a test holds them to it. `(*SKIP)` is added where
     * PCRE would read a run of text again from every place in it: what cannot match
     * after one start of the run cannot match after another, so the search goes on
     * after it. It changes how long a search takes and not what it finds.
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
            '[Aa][Uu][Tt][Hh][Oo][Rr][Ii][Zz][Aa][Tt][Ii][Oo][Nn][\]\\\\"\' \t]*[:=][>\[\\\\"\' \t]*(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([^\x00-\x20"\'\\\\]+)',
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
        ['query', '(?:code|sig(?:nature)?)=([A-Za-z0-9._~%+/=*-]{16,})(*SKIP)&', self::RANDOM],
        [
            'netrc',
            'machine[ \t]+[^ \t]+[ \t]+login[ \t]+[^ \t]+[ \t]+password[ \t]+([^ \t"\'\\\\]+)',
            null,
        ],
        ['jwt', 'eyJ[A-Za-z0-9_-]{10,}(*SKIP)\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}', null],
        ['github', 'gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}', null],
        ['gitlab', 'glpat-[A-Za-z0-9._-]{20,}', null],
        [
            'google',
            'ya29\.[A-Za-z0-9._-]{10,}|GOCSPX-[A-Za-z0-9_-]{10,}|AIza[A-Za-z0-9_-]{30,}',
            null,
        ],
        ['slack', 'xox[abeoprs]-[A-Za-z0-9-]{10,}', null],
        ['stripe', '(?:[rs]k_(?:live|test)|whsec)_[A-Za-z0-9+/=]{10,}', self::RANDOM],
        ['aws', 'A(?:KIA|SIA)[A-Z0-9]{16,}', 'A(?:KIA|SIA)[A-Z]*(*SKIP)[0-9]'],
    ];

    /**
     * Whether what it finds may go on past its line.
     *
     * @internal
     */
    public bool $block;

    private Pattern $pattern;

    private ?Pattern $proof;

    /**
     * The shape `name`, which is what a report calls it, matched by `pattern`.
     *
     * With a `proof`, it fires only where that is found in what would be removed. It is
     * the second look a pattern without look-ahead cannot take: `Basic` and eight
     * letters is a header in one line and `Basic subscription` in the next.
     *
     * @throws InvalidRule where a pattern cannot be read
     */
    public function __construct(public string $name, string $pattern, ?string $proof = null)
    {
        $this->block = $pattern === KeyLines::PATTERN;
        $this->pattern = new Pattern($name, $pattern);
        $this->proof = $proof === null ? null : new Pattern($name, $proof);
    }

    /**
     * The shapes that ship, for a list that adds to them or leaves some out.
     *
     * @return list<self>
     */
    public static function standard(): array
    {
        return array_map(static fn(array $shape): self => new self(...$shape), self::STANDARD);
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
        $matches = $this->pattern->all($line);
        if ($matches === null) {
            return [[0, \strlen($line)]];
        }
        $found = [];
        foreach ($matches as $groups) {
            [$text, $start] = isset($groups[1][0]) ? $groups[1] : $groups[0];
            $text = (string) $text;
            if ($text !== '' && $this->proof?->in($text) !== false) {
                $found[] = [$start, $start + \strlen($text)];
            }
        }

        return $found;
    }
}
