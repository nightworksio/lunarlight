<?php

declare(strict_types=1);

namespace Lunarlight\Glob;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Glob\Internal\Bracket;
use SensitiveParameter;
use Stringable;

/**
 * A pattern over paths: `*` stands for any run of characters within one segment, `?` for any one
 * character of a segment, and a segment that is `**` alone for any number of segments.
 *
 * A path is matched whole, as it is written: segments are parted by `/`, case counts, and nothing
 * is normalised, so `./a` is not `a`. Every other character, `[`, `]`, `\`, `!` and `{` among
 * them, stands for itself, unless {@see Options::$classes} reads `[...]` as a class or
 * {@see Options::$escapes} reads `\` as an escape. A leading `.` is a character like any other,
 * so `*` and a class take `.env`.
 *
 * `**` is a deep segment only where it is a whole segment, and only with {@see Options::$deep},
 * which is on by default, as gitignore reads it: `**` first is any directories, the root
 * included; between, `a/**` `/b` is `a/b`, `a/x/b`, `a/x/y/b`; last, everything below and not the
 * directory itself; alone, every path. Any other run of stars, `a**` or `***`, is one `*`.
 *
 * A glob holds at most {@see Glob::MOST_BYTES}. Matching never backtracks: it walks the path
 * once, keeping every place in the glob the path so far can have reached, so it takes time in
 * proportion to the glob's length times the path's, whatever the glob holds.
 *
 * Text that is not UTF-8, a glob or a path, is read with each piece that is none as U+FFFD, as
 * Rust's lossy reading reads it. A glob names paths, never a secret, so it is shown as written.
 */
final readonly class Glob implements Stringable
{
    /**
     * The most bytes of a glob that are read: the longest path Linux takes. A glob is written by a
     * person, in a configuration, and one this long is not naming paths any more.
     */
    public const int MOST_BYTES = 4096;

    /** The character itself. */
    private const int CHARACTER = 0;

    /** Any one character but `/`. */
    private const int ONE = 1;

    /** Any run of characters without `/`, none included. */
    private const int STAR = 2;

    /**
     * Nothing, or a leap past the tokens before the place it names. A `**` `/` before more of the
     * glob is this leap, then {@see Glob::REST} and a `/`: no segment at all, or any run of them,
     * each with the `/` after it.
     */
    private const int SKIP = 3;

    /** Anything at all, `/` included: `**` as the last segment, and the segments of a `**` `/`. */
    private const int REST = 4;

    /** Any one character but `/` that the class of this place in the glob's classes takes. */
    private const int BRACKET = 5;

    /** The segment that stands for any number of segments. */
    private const string DEEP = '**';

    /**
     * @param list<array{int, int|string}> $tokens each a kind of step and what it holds
     * @param list<Bracket> $classes the classes its {@see Glob::BRACKET} tokens name, in the order written
     * @param array<int, array<int, true>> $closures by each place, the places reached from it by taking nothing
     */
    private function __construct(
        #[SensitiveParameter]
        private string $written,
        #[SensitiveParameter]
        private array $tokens,
        #[SensitiveParameter]
        private array $classes,
        #[SensitiveParameter]
        private array $closures,
        #[SensitiveParameter]
        private string $base,
        private ?int $depth,
        private bool $confined,
    ) {}

    /**
     * The path glob `pattern`, read with {@see Options::new()}.
     *
     * @throws GlobError too long, where it is longer than {@see Glob::MOST_BYTES}
     */
    public static function new(string $pattern): self
    {
        return self::with($pattern, Options::new());
    }

    /**
     * The glob `pattern`, read as `options` say.
     *
     * @throws GlobError too long, where it is longer than {@see Glob::MOST_BYTES}, and, where it
     *                   is confined, the reason it leaves its root
     */
    public static function with(string $pattern, Options $options): self
    {
        $pattern = Utf8::lossy($pattern);
        if (\strlen($pattern) > self::MOST_BYTES) {
            throw new GlobError(Reason::TooLong, \strlen($pattern));
        }
        if ($options->confined) {
            self::staysBelow($pattern);
        }
        $segments = explode('/', $pattern);
        $last = \count($segments) - 1;
        $tokens = [];
        $classes = [];
        $literal = [];
        $wild = false;
        $deep = false;
        $directories = false;
        foreach ($segments as $at => $written) {
            $before = $directories;
            // The `/` before this segment, unless the `**/` before it took it.
            if ($at > 0 && !$before) {
                $tokens[] = [self::CHARACTER, '/'];
            }
            $whole = $options->deep && $written === self::DEEP;
            $directories = $whole && $at !== $last;
            if ($whole) {
                $deep = true;
                $wild = true;
                if ($directories && !$before) {
                    $past = \count($tokens) + 3;
                    array_push($tokens, [self::SKIP, $past], [self::REST, 0], [self::CHARACTER, '/']);
                } elseif (!$directories) {
                    $tokens[] = [self::REST, 0];
                }

                continue;
            }
            $from = \count($tokens);
            self::segment($written, $options, $tokens, $classes);
            $spelt = '';
            $read = \array_slice($tokens, $from);
            foreach ($read as [$kind, $character]) {
                if ($kind !== self::CHARACTER) {
                    $wild = true;

                    break;
                }
                $spelt .= $character;
            }
            if (!$wild) {
                $literal[] = $spelt;
            }
        }

        return new self($pattern, $tokens, $classes, self::closures($tokens), implode('/', $literal), $deep ? null : \count($segments), $options->confined);
    }

    /**
     * Whether `path`, read from a directory, stays below it.
     *
     * A path that stays below is relative, parted by `/`, and climbs through no `..`. One that
     * starts at the root of a file system, with `/` or `\` or a drive such as `C:`, leaves, and so
     * does one with a `..` segment, even where a segment before it would take it back: `a/../b` is
     * refused rather than worked out, since what `a` is, a link among them, is the file system's
     * to say. A `\` anywhere is refused, as one file system reads it as a separator and another as
     * a character of a name. Empty and `.` segments stay where they are, and are let through.
     *
     * @throws GlobError the first of absolute, backslash and parent that `path` breaks, in that order
     */
    public static function staysBelow(#[SensitiveParameter] string $path): void
    {
        $leaves = self::leaves($path);
        if ($leaves !== null) {
            throw new GlobError($leaves);
        }
    }

    /** The glob, as it is written. */
    public function text(): string
    {
        return $this->written;
    }

    public function __toString(): string
    {
        return $this->written;
    }

    /**
     * Whether it holds no wildcard, so that it matches one path alone: the path written as the
     * glob is, or, with {@see Options::$escapes}, as its characters spell it once each escape is
     * read.
     */
    public function isLiteral(): bool
    {
        return array_all($this->tokens, static fn(array $token): bool => $token[0] === self::CHARACTER);
    }

    /**
     * The directory every path it matches is in or is: its segments before the first that holds
     * a wildcard, `src` of `src/**` `/*.rs`, and the whole glob where it holds none. Empty where
     * its first segment holds one. A class is a wildcard, and an escape is the character it
     * escapes, so `a\*b/*` read with escapes has the base `a*b`. A walk that looks for its paths
     * starts here.
     */
    public function base(): string
    {
        return $this->base;
    }

    /**
     * How many segments every path it matches has, or null where a deep `**` lets a path have
     * any number. A walk that looks for its paths goes no deeper.
     */
    public function depth(): ?int
    {
        return $this->depth;
    }

    /**
     * Whether the whole of `path` matches it.
     *
     * A confined glob matches no path that leaves its root, as {@see Glob::staysBelow()} says, so
     * `*` `/x` never takes `../x`.
     */
    public function matches(#[SensitiveParameter] string $path): bool
    {
        $path = Utf8::lossy($path);
        if ($this->confined && self::leaves($path) !== null) {
            return false;
        }
        // Every place in the glob the path so far can have reached, each once. The place past
        // the last token is the end.
        $reached = $this->closures[0];
        foreach (Pcre::pieces('//u', $path) as $character) {
            $next = [];
            $other = $character !== '/';
            foreach (array_keys($reached) as $at) {
                [$kind, $holds] = $this->tokens[$at] ?? [self::SKIP, 0];
                [$stay, $on] = match ($kind) {
                    self::CHARACTER => [false, $holds === $character],
                    self::ONE => [false, $other],
                    self::BRACKET => [false, $this->classes[(int) $holds]->takes($character)],
                    self::STAR => [$other, false],
                    self::REST => [true, false],
                    default => [false, false],
                };
                if ($stay) {
                    $next += $this->closures[$at];
                }
                if ($on) {
                    $next += $this->closures[$at + 1];
                }
            }
            if ($next === []) {
                return false;
            }
            $reached = $next;
        }

        return isset($reached[\count($this->tokens)]);
    }

    /**
     * By each place of `tokens`, the end among them, the places reached from it by taking
     * nothing: past a token that may take nothing, and a leap's place. Each such token leads
     * only to places after it, so they are worked out from the end.
     *
     * @param list<array{int, int|string}> $tokens
     *
     * @return array<int, array<int, true>>
     */
    private static function closures(#[SensitiveParameter] array $tokens): array
    {
        $closures = [];
        for ($at = \count($tokens); $at >= 0; --$at) {
            $reach = [$at => true];
            [$kind, $holds] = $tokens[$at] ?? [self::CHARACTER, ''];
            if ($kind === self::SKIP) {
                $reach += $closures[(int) $holds] ?? [];
            }
            if (\in_array($kind, [self::SKIP, self::STAR, self::REST], true)) {
                $reach += $closures[$at + 1] ?? [];
            }
            $closures[$at] = $reach;
        }

        return $closures;
    }

    /**
     * The tokens of one segment, read as `options` say, added to `tokens`, each class added to
     * `classes`.
     *
     * @param list<array{int, int|string}> $tokens
     * @param list<Bracket> $classes
     */
    private static function segment(
        #[SensitiveParameter]
        string $text,
        Options $options,
        #[SensitiveParameter]
        array &$tokens,
        #[SensitiveParameter]
        array &$classes,
    ): void {
        $characters = Pcre::pieces('//u', $text);
        $at = 0;
        while (isset($characters[$at])) {
            $written = $characters[$at++];
            $token = match (true) {
                $written === '*' => [self::STAR, 0],
                $written === '?' => [self::ONE, 0],
                $written === '\\' && $options->escapes => [self::CHARACTER, $characters[$at++] ?? '\\'],
                $written === '[' && $options->classes => null,
                default => [self::CHARACTER, $written],
            };
            if ($token === null) {
                $read = Bracket::read($characters, $at, $options->escapes);
                if ($read === null) {
                    $token = [self::CHARACTER, '['];
                } else {
                    [$classes[], $at] = $read;
                    $token = [self::BRACKET, \count($classes) - 1];
                }
            }
            // A run of stars is one star: both take the same runs.
            $previous = $tokens[array_key_last($tokens) ?? 0][0] ?? null;
            if ($token[0] !== self::STAR || $previous !== self::STAR) {
                $tokens[] = $token;
            }
        }
    }

    /** Why `path` leaves the directory it is read from, or null where it stays below it. */
    private static function leaves(#[SensitiveParameter] string $path): ?Reason
    {
        if (preg_match('/^[A-Za-z]:/', $path) === 1 || str_starts_with($path, '/') || str_starts_with($path, '\\')) {
            return Reason::Absolute;
        }
        if (str_contains($path, '\\')) {
            return Reason::Backslash;
        }

        return \in_array('..', explode('/', $path), true) ? Reason::Parent : null;
    }
}
