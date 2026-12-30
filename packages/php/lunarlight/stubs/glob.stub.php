<?php

// The classes ext-lunarlight registers for `glob`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Glob\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Glob {
    use Countable;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use Stringable;
    use TypeError;
    use ValueError;

    /**
     * Why a glob is refused, why a path does not stay below its root, or why a glob cannot write a
     * path back, by the name each has in every language.
     */
    enum Reason: string
    {
        /** The glob is longer than its limits take. */
        case TooLong = 'too_long';

        /** It starts at the root of a file system rather than below one: with `/` or `\`, or a drive. */
        case Absolute = 'absolute';

        /** A segment of it is `..`, which climbs out of the directory it is in. */
        case Parent = 'parent';

        /** It holds a `\`, which one file system reads as a separator and another as a character. */
        case Backslash = 'backslash';

        /** Read strictly, a class that its segment never closes, `[]` and `[!]` among them. */
        case Unclosed = 'unclosed';

        /** Read strictly, a range of a class whose end is below its start, such as `[z-a]`. */
        case Backward = 'backward';

        /** Read strictly with slots, a slot written with a form other than `word`, such as `{to:wrod}`. */
        case UnknownForm = 'unknown_form';

        /** A `?`, a class or a word that no capture gives a text to be written back with. */
        case Unfilled = 'unfilled';

        /** A text given a wildcard within a segment holds a `/`. */
        case Slash = 'slash';

        /** A text given a named slot is longer than a slot takes. */
        case SlotTooLong = 'slot_too_long';

        /** A text given a wildcard is not one it takes. */
        case Untaken = 'untaken';
    }

    /**
     * Why a glob is refused, why a path does not stay below its root, or why a glob cannot write a
     * path back: the reason, and the numbers the crate says it with. It holds nothing of the glob or
     * the path. Only the extension makes one.
     */
    final class GlobError extends RuntimeException implements Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /** How long the glob, or the text given a slot, is, in bytes: for a reason that is too long. */
        public readonly ?int $length;

        /** The most bytes read of a glob, or that a slot takes: for a reason that is too long. */
        public readonly ?int $most;

        /** Where the `{` of a slot of an unknown form is in the glob, in bytes. */
        public readonly ?int $at;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * How long a glob may be, how long two may be that are compared, and how much of a path a named
     * slot takes. Matching takes time in proportion to the glob's length times the path's, comparing
     * two in proportion to the product of their lengths, past whose bound they are said to overlap
     * without being compared, the cautious answer.
     */
    final class Limits
    {
        /** The most bytes of a glob that are read, unless the limits say otherwise. */
        public const int MOST_BYTES = 4096;

        /** The largest product of two globs' lengths, each one more, that are compared. */
        public const int MOST_PRODUCT = 16_785_409;

        /** The most bytes a named slot takes of a path. */
        public const int MOST_SLOT = 255;

        /** The reader's own limits. */
        public function __construct()
        {
        }

        /**
         * The same limits, reading a glob of at most `bytes` bytes.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function bytes(int $bytes): self
        {
        }

        /**
         * The same limits, comparing two globs where the product of their lengths, each one more, is
         * at most `product`.
         *
         * @throws ValueError where `product` is below 0
         */
        public function product(int $product): self
        {
        }

        /**
         * The same limits, a named slot taking at most `bytes` bytes of a path.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function slot(int $bytes): self
        {
        }

        public function mostBytes(): int
        {
        }

        public function mostProduct(): int
        {
        }

        public function mostSlot(): int
        {
        }
    }

    /**
     * How a glob is read. `new Options()` reads a path glob: `**` as a whole segment crosses
     * directories, the glob may name a path outside its root, and `[`, `\` and `{` stand for
     * themselves. Each method answers options that read one thing otherwise.
     */
    final class Options
    {
        public function __construct()
        {
        }

        /**
         * Whether a segment that is `**` alone stands for any number of segments. Without it, `**` is a
         * `*`, and a path matches only where it has as many segments as the glob. On by default.
         */
        public function deep(bool $deep): self
        {
        }

        /**
         * Whether the glob is read over paths parted by `/`, or over a name, in which `/` is a
         * character like any other: a branch, an environment, a version. On by default.
         */
        public function segments(bool $segments): self
        {
        }

        /**
         * Whether a class written wrongly is refused rather than read as `fnmatch` reads it, and,
         * where slots are read, a slot of a form other than `word`. Off by default.
         */
        public function strict(bool $strict): self
        {
        }

        public function limits(Limits $limits): self
        {
        }

        /**
         * Whether the glob is kept below its root: refused where it names a path that leaves it, and
         * matching no path that does. Off by default.
         */
        public function confined(bool $confined): self
        {
        }

        /** Whether `[...]` is a class, as `fnmatch` reads one. Off by default. */
        public function classes(bool $classes): self
        {
        }

        /**
         * Whether `?` stands for any one character of a segment, or for itself: a glob over addresses,
         * in which `?` begins a query, or of a format whose one wildcard is `*` has no such wildcard.
         * On by default.
         */
        public function questions(bool $questions): self
        {
        }

        /** Whether a `\` takes the character after it as itself. Off by default. */
        public function escapes(bool $escapes): self
        {
        }

        /** Whether `{name}` is a named slot, and `{name:word}` a word. Off by default. */
        public function slots(bool $slots): self
        {
        }
    }

    /**
     * A pattern over paths: `*` is any run of characters within a segment, `?` any one character of
     * a segment, and a segment that is `**` alone any number of segments, as gitignore reads them.
     * Nothing else is read unless its options ask for classes, escapes or named slots. A path is
     * matched whole and as it is written, in time in proportion to the glob's length times the
     * path's. A glob and a path are UTF-8.
     */
    final class Glob implements Stringable
    {
        /**
         * `text`, read with `options`, or as a path glob where none are given.
         *
         * @throws GlobError where `text` is longer than the limits take, leaves its root where it is
         *                   confined, or, read strictly, holds a class or a slot written wrongly
         */
        public function __construct(string $text, ?Options $options = null)
        {
        }

        /** Whether the whole of `path` matches. A confined glob matches no path that leaves its root. */
        public function matches(string $path): bool
        {
        }

        /**
         * Whether a path that begins with `beginning`, or is it, could match. A walk of a directory asks
         * it of each directory with a `/` after it, and passes over one that leads to no path the glob
         * matches. It errs towards saying that one could.
         */
        public function couldMatch(string $beginning): bool
        {
        }

        /**
         * What each wildcard took of `path`, where the whole of it matches, each, the first first,
         * taking as little as the rest of the glob lets it; or null. Where `accepts` is given, each
         * named slot takes only a text it answers true for, asked at most once for each slot and
         * each text the slot may take, and never of a word.
         *
         * @param (callable(Candidate): bool)|null $accepts
         * @throws TypeError where `accepts` is not callable or answers other than a bool, and
         *                   whatever `accepts` throws
         */
        public function captures(string $path, ?callable $accepts = null): ?Captures
        {
        }

        /**
         * The path this glob matches whose wildcards take what `captures` took, each named slot in
         * `values` taking the value given for its name instead. The wildcard at each place takes the
         * text of the capture at the same place, so what another glob with its wildcards in the same
         * order took writes a path for this one. A predicate the captures were held to is not asked
         * again.
         *
         * @param array<array-key, string> $values
         * @throws GlobError at the first wildcard that cannot be written
         * @throws TypeError where a value is not a string
         */
        public function fill(Captures $captures, ?array $values = null): string
        {
        }

        /**
         * Whether one path matches both globs, worked out exactly up to the lower bound of their
         * limits on the product of their lengths, past which they are said to, the cautious answer.
         */
        public function overlaps(Glob $other): bool
        {
        }

        /** The directory every path the glob matches is in: the segments before its first wildcard. */
        public function base(): string
        {
        }

        /** How many segments every path the glob matches has, or null where that is not fixed. */
        public function depth(): ?int
        {
        }

        /** Whether the glob holds no wildcard, and so matches one path alone. */
        public function isLiteral(): bool
        {
        }

        /** How many characters every path the glob matches holds as the glob writes them. */
        public function literalCharacters(): int
        {
        }

        /**
         * That `path`, read from a directory, stays in it: relative, parted by `/`, and climbing
         * through no `..`.
         *
         * @throws GlobError of {@see Reason::Absolute}, {@see Reason::Backslash} or
         *                   {@see Reason::Parent} where it does not
         */
        public static function staysBelow(string $path): void
        {
        }

        /**
         * The segments `path` keeps, where it stays in the directory it is read from: the path
         * parted by `/`, its empty and `.` segments passed over, so `./a//b/` keeps `a` and `b`.
         * What is kept is held to the same rule as what was written, so `./C:x`, a place on a
         * drive without its `.`, is refused; and what is answered, joined by `/`, is answered as
         * itself. A path that names the directory itself, or is empty, keeps none.
         *
         * @return list<string>
         *
         * @throws GlobError of {@see Reason::Absolute}, {@see Reason::Backslash} or
         *                   {@see Reason::Parent} where it leaves as it is written, and of
         *                   {@see Reason::Absolute} where what it keeps starts with a drive
         */
        public static function keptBelow(string $path): array
        {
        }

        /** The glob as it is written. */
        public function __toString(): string
        {
        }
    }

    /** What a wildcard of a glob is, by the name it has in every language. */
    enum Wildcard: string
    {
        /** `*`, a run of stars, and `**` where it is no deep segment. */
        case Star = 'star';

        /** `?`. */
        case One = 'one';

        /** A class, such as `[a-z]`. */
        case CharacterClass = 'class';

        /** A deep segment, `**` alone, whose text holds the slash after each segment it took. */
        case Deep = 'deep';

        /** A named slot, `{name}`, or a word, `{name:word}`. */
        case Slot = 'slot';
    }

    /**
     * What each wildcard of a glob took of a path it matches, in the order the glob writes them.
     * Only the extension makes one.
     */
    final class Captures implements Countable
    {
        private function __construct()
        {
        }

        /** How many wildcards the glob has. */
        public function count(): int
        {
        }

        /** What the wildcard at `at` took, the first at 0, or null where the glob has none there. */
        public function get(int $at): ?Capture
        {
        }

        /**
         * What each wildcard took, the first first.
         *
         * @return list<Capture>
         */
        public function all(): array
        {
        }

        /** What the first slot named `name` took, or null where no slot has that name. */
        public function named(string $name): ?string
        {
        }
    }

    /** What one wildcard of a glob took of a path, and where, in bytes. Only the extension makes one. */
    final class Capture
    {
        public readonly Wildcard $wildcard;

        /** The name of the slot that took it, for {@see Wildcard::Slot} alone. */
        public readonly ?string $name;

        /** What it took, which may be nothing. */
        public readonly string $text;

        public readonly int $start;

        public readonly int $end;

        private function __construct()
        {
        }
    }

    /**
     * What a named slot would take of a path, which a predicate is asked of: the slot's name, the
     * text, where in the path it is, in bytes, and what of the path follows it. Only the extension
     * makes one.
     */
    final class Candidate
    {
        public readonly string $name;

        public readonly string $text;

        public readonly int $start;

        public readonly int $end;

        /** The rest of the path after it, which the rest of the glob is to take. */
        public readonly string $after;

        private function __construct()
        {
        }
    }
}
