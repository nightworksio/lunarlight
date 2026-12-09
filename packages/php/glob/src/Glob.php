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

    /** Any one character but `/`. */
    private const int ONE = 1;

    /** Any run of characters without `/`, none included. */
    private const int STAR = 2;

    /**
     * Nothing, or a leap past the tokens before the place the glob's leaps name for it. A `**`
     * `/` before more of the glob is this leap, then {@see Glob::REST} and a `/`: no segment at
     * all, or any run of them, each with the `/` after it. No place a path reaches is one of
     * these: what is reached from it by taking nothing is reached in its stead.
     */
    private const int SKIP = 3;

    /** Anything at all, `/` included: `**` as the last segment, and the segments of a `**` `/`. */
    private const int REST = 4;

    /** Any one character but `/` that the class the glob's classes hold for this place takes. */
    private const int BRACKET = 5;

    /** The segment that stands for any number of segments. */
    private const string DEEP = '**';

    /**
     * @param list<int|string> $compiled its tokens, each a character, which takes itself, or a kind of step
     * @param array<int, Bracket> $classes by the place of each {@see Glob::BRACKET}, its class
     * @param array<int, array<int, int>> $closures by each place, the places reached from it by
     *                                              taking nothing, each by itself
     */
    private function __construct(
        #[SensitiveParameter]
        private string $written,
        #[SensitiveParameter]
        private array $compiled,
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
        $leaps = [];
        $literal = [];
        $wild = false;
        $deep = false;
        $directories = false;
        foreach ($segments as $at => $written) {
            $before = $directories;
            // The `/` before this segment, unless the `**/` before it took it.
            if ($at > 0 && !$before) {
                $tokens[] = '/';
            }
            $whole = $options->deep && $written === self::DEEP;
            $directories = $whole && $at !== $last;
            if ($whole) {
                $deep = true;
                $wild = true;
                if ($directories && !$before) {
                    $leaps[\count($tokens)] = \count($tokens) + 3;
                    array_push($tokens, self::SKIP, self::REST, '/');
                } elseif (!$directories) {
                    $tokens[] = self::REST;
                }

                continue;
            }
            $from = \count($tokens);
            self::segment($written, $options, $tokens, $classes);
            $read = \array_slice($tokens, $from);
            $wild = $wild || !array_all($read, self::character(...));
            if (!$wild) {
                $literal[] = implode('', $read);
            }
        }

        return new self(
            $pattern,
            $tokens,
            $classes,
            self::closures($tokens, $leaps),
            implode('/', $literal),
            $deep ? null : \count($segments),
            $options->confined,
        );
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
        return array_all($this->compiled, self::character(...));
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
            foreach ($reached as $at) {
                $token = $this->compiled[$at] ?? null;
                // The place the path is at once the token here takes the character: past the
                // token, still at it for a run, or none where it does not take it.
                $to = match (true) {
                    \is_string($token) => $token === $character ? $at + 1 : null,
                    $token === self::ONE => $other ? $at + 1 : null,
                    $token === self::BRACKET => $this->classes[$at]->takes($character) ? $at + 1 : null,
                    $token === self::STAR => $other ? $at : null,
                    $token === self::REST => $at,
                    // The end, which takes nothing more.
                    default => null,
                };
                if ($to !== null) {
                    $next += $this->closures[$to];
                }
            }
            $reached = $next;
        }

        return isset($reached[\count($this->compiled)]);
    }

    /**
     * By each place of `tokens`, the end among them, the places reached from it by taking
     * nothing: itself, past a token that may take nothing, and the place a leap names in
     * `leaps`, in the stead of the leap. Each such token leads only to places after it, so they
     * are worked out from the end.
     *
     * @param list<int|string> $tokens
     * @param array<int, int> $leaps
     *
     * @return array<int, array<int, int>>
     */
    private static function closures(#[SensitiveParameter] array $tokens, #[SensitiveParameter] array $leaps): array
    {
        $closures = [];
        for ($at = \count($tokens); $at >= 0; --$at) {
            $closures[$at] = self::reach($tokens[$at] ?? null, $at, $closures, $leaps);
        }

        return $closures;
    }

    /**
     * The places reached by taking nothing from place `at`, which holds `token`, or is the end
     * where that is null, from those of the places after it.
     *
     * @param array<int, array<int, int>> $after
     * @param array<int, int> $leaps
     *
     * @return array<int, int>
     */
    private static function reach(
        #[SensitiveParameter]
        int|string|null $token,
        int $at,
        #[SensitiveParameter]
        array $after,
        #[SensitiveParameter]
        array $leaps,
    ): array {
        return match ($token) {
            self::SKIP => $after[$leaps[$at]] + $after[$at + 1],
            self::STAR, self::REST => [$at => $at] + $after[$at + 1],
            default => [$at => $at],
        };
    }

    /**
     * The tokens of one segment, read as `options` say, added to `tokens`, each class added to
     * `classes`.
     *
     * @param list<int|string> $tokens
     * @param array<int, Bracket> $classes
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
                $written === '*' => self::STAR,
                $written === '?' => self::ONE,
                $written === '\\' && $options->escapes => $characters[$at++] ?? '\\',
                $written === '[' && $options->classes => null,
                default => $written,
            };
            if ($token === null) {
                $read = Bracket::read($characters, $at, $options->escapes);
                if ($read === null) {
                    $token = '[';
                } else {
                    [$classes[\count($tokens)], $at] = $read;
                    $token = self::BRACKET;
                }
            }
            // A run of stars is one star: both take the same runs, and one keeps the places, and
            // the places each reaches, few.
            // @infection-ignore-all equivalent: a run of stars takes what one star takes
            $again = $token === self::STAR && end($tokens) === self::STAR;
            if (!$again) {
                $tokens[] = $token;
            }
        }
    }

    /** Whether `token` is a character, which takes itself, rather than a kind of step. */
    private static function character(#[SensitiveParameter] int|string $token): bool
    {
        return \is_string($token);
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
