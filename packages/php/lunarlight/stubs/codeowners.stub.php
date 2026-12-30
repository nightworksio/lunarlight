<?php

// The classes ext-lunarlight registers for `codeowners`, as PHP declares them, for an analysis and
// for an editor, under `Lunarlight\Codeowners\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Codeowners {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use Stringable;
    use ValueError;

    /** The forge a file is read as, by the name every language spells it with. */
    enum Forge: string
    {
        /** GitHub, a GitHub Enterprise Server or a GHE.com tenant. */
        case GitHub = 'github';

        /** GitLab.com, or a self-managed GitLab. */
        case GitLab = 'gitlab';

        /** Forgejo, such as Codeberg, and Gitea. */
        case Forgejo = 'forgejo';
    }

    /** What a line names as an owner, by the word every language spells it with. */
    enum OwnerKind: string
    {
        /** A person by login: `@login` on GitHub and Forgejo. */
        case User = 'user';

        /** An organisation's team: `@org/team` on GitHub and Forgejo. */
        case Team = 'team';

        /** A GitLab group or subgroup: `@group/subgroup`. */
        case Group = 'group';

        /**
         * A GitLab `@name`: a person or a top-level group, which the file alone does not tell
         * apart.
         */
        case Name = 'name';

        /** A person by email address. */
        case Email = 'email';

        /** A GitLab role, such as `@@maintainer`. */
        case Role = 'role';
    }

    /**
     * An owner a line names, as its forge writes it. Whether it exists, and may own anything, is
     * the forge's to say.
     */
    final class Owner implements Stringable
    {
        /** What it names. */
        public readonly OwnerKind $kind;

        /**
         * The owner as its forge writes it: `@octocat`, `@org/team`, `docs@example.com`,
         * `@@maintainer`.
         */
        public readonly string $written;

        private function __construct()
        {
        }

        /** The owner as its forge writes it. */
        public function __toString(): string
        {
        }
    }

    /** A line the file's forge reads: its pattern and its owners. */
    final class Rule
    {
        /** The line's number, from 1. */
        public readonly int $line;

        /** The pattern as the line writes it, without the `!` that negates it. */
        public readonly string $pattern;

        /**
         * Whether a `!` opens the pattern: on GitLab an exemption, which takes a path it matches
         * out of its section; on Forgejo a rule that applies to each path its expression does not
         * match.
         */
        public readonly bool $negated;

        /** The name of the GitLab section it is in, or nothing on GitHub and Forgejo. */
        public readonly ?string $section;

        /**
         * Whether its heading is optional, `^[Name]`, so that its owners' approval is not required:
         * GitLab's alone.
         */
        public readonly bool $optional;

        /**
         * How many approvals its heading asks for, `[Name][2]`, and 0 where it asks for no number:
         * GitLab's alone.
         */
        public readonly int $approvals;

        private function __construct()
        {
        }

        /**
         * The owners it names, in the order the forge reads them. It may name none, and then the
         * paths it decides have no owner.
         *
         * @return list<Owner>
         */
        public function owners(): array
        {
        }
    }

    /** A GitLab section: the entries under one or more headings of its name. */
    final class Section
    {
        /**
         * Its name, as its first heading writes it: `codeowners` for the entries before any
         * heading.
         */
        public readonly string $name;

        /**
         * Whether it is optional: it has entries, and every one of them is under an optional
         * heading.
         */
        public readonly bool $optional;

        private function __construct()
        {
        }
    }

    /** Why a line is skipped, by the name each has in every language. */
    enum SkippedReason: string
    {
        /** The line is longer than is read. */
        case TooLong = 'too_long';

        /** The line names more owners than are read. */
        case TooManyOwners = 'too_many_owners';

        /** GitHub: the pattern starts with `!`. */
        case Negated = 'negated';

        /** GitHub: the pattern starts with `\#`. */
        case EscapedComment = 'escaped_comment';

        /** GitHub: the pattern holds `[`. */
        case CharacterClass = 'class';

        /** GitHub: the pattern holds `\`. */
        case Escape = 'escape';

        /** GitHub: the pattern names no path, or holds `//`. */
        case NoPath = 'no_path';

        /** GitHub: a word after the pattern is no `@login`, `@org/team` or email address. */
        case NotAnOwner = 'not_an_owner';

        /** Forgejo: the line names no owner Forgejo reads. */
        case NoOwner = 'no_owner';

        /** GitLab: the line opens a section heading and never closes it. */
        case UnclosedHeading = 'unclosed_heading';

        /** GitLab: a later entry of the same section writes the same pattern. */
        case Replaced = 'replaced';

        /** Forgejo: the pattern is no regular expression that is read. */
        case Regex = 'regex';

        /** Forgejo: the expression compiles to more than is held. */
        case Compiled = 'compiled';

        /** The pattern is longer than is read. */
        case PatternTooLong = 'pattern_too_long';

        /** Forgejo: the line is 64 KiB or longer, at which Forgejo stops reading the file. */
        case EndsReading = 'ends_reading';
    }

    /**
     * A line of the file that gives no owner, and why. It matches no path, so on GitHub and GitLab
     * the matching line before it decides instead.
     */
    final class Skipped
    {
        /** The line's number, from 1. */
        public readonly int $line;

        /** Why it is skipped. */
        public readonly SkippedReason $reason;

        /**
         * Why, in the crate's words, which quote at most an owner the line writes or what is wrong
         * with a regular expression.
         */
        public readonly string $because;

        /** The number of the line that replaces it, for {@see SkippedReason::Replaced} alone. */
        public readonly ?int $by;

        private function __construct()
        {
        }
    }

    /**
     * Why a file is refused whole, or a path's owners are not looked for, by the name each has in
     * every language. An object PHP makes with no constructor holds the first, which PHP never
     * makes of a final class of an extension.
     */
    enum Reason: string
    {
        /** The file is longer than is read. */
        case TooLong = 'too_long';

        /** The file has more lines than are read. */
        case TooManyLines = 'too_many_lines';

        /** A Forgejo file's expressions compile to more than is held together. */
        case Compiled = 'compiled';

        /** The path is longer than is matched. */
        case PathTooLong = 'path_too_long';
    }

    /**
     * Why a file is refused whole, or a path's owners are not looked for: the reason, how much
     * there was and the limit it passed. It holds nothing of the file or of the path.
     */
    final class CodeownersError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /**
         * How much there was, in bytes or lines: for each reason but {@see Reason::Compiled}, whose
         * expressions are not counted past their limit.
         */
        public readonly ?int $found;

        /** The limit passed, in bytes or lines. */
        public readonly ?int $most;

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

        /** This error, explained, as the problem `code`. */
        public function explain(Code $code): Problem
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
     * How much of a CODEOWNERS file is read, and how long a path may be.
     *
     * Anyone who can push to a branch writes its CODEOWNERS file, so it is read as a stranger's
     * text. A file past its bytes or its lines is refused whole, since a part read under "the last
     * match wins" can give a path owners the forge does not; a line past a line's bounds is
     * skipped. Each setting answers new limits.
     */
    final class Limits
    {
        /**
         * The most bytes of a file that are read, unless the limits say otherwise: 3 MiB, as GitHub
         * reads.
         */
        public const int MOST_BYTES = 3 << 20;

        /** The most lines of a file that are read, unless the limits say otherwise. */
        public const int MOST_LINES = 4000;

        /** The most bytes of a line that are read, unless the limits say otherwise. */
        public const int MOST_LINE_BYTES = 4096;

        /** The most bytes of a line's pattern that are read, unless the limits say otherwise. */
        public const int MOST_PATTERN_BYTES = 4096;

        /** The most owners a line names, unless the limits say otherwise. */
        public const int MOST_OWNERS = 100;

        /** The most bytes of a path whose owners are asked for, unless the limits say otherwise. */
        public const int MOST_PATH_BYTES = 4096;

        /**
         * The most bytes one Forgejo line's expression compiles to, unless the limits say
         * otherwise: 256 KiB.
         */
        public const int MOST_COMPILED_LINE = 256 << 10;

        /**
         * The most bytes a Forgejo file's expressions compile to together, unless the limits say
         * otherwise: 16 MiB.
         */
        public const int MOST_COMPILED = 16 << 20;

        /** The reader's own limits, each its `MOST_` constant. */
        public function __construct()
        {
        }

        /**
         * The same limits, refusing a file of more than `bytes` bytes.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function bytes(int $bytes): self
        {
        }

        /**
         * The same limits, refusing a file of more than `lines` lines.
         *
         * @throws ValueError where `lines` is below 0
         */
        public function lines(int $lines): self
        {
        }

        /**
         * The same limits, skipping a line longer than `bytes`, its line end left out.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function lineBytes(int $bytes): self
        {
        }

        /**
         * The same limits, skipping a line whose pattern is longer than `bytes`, counted as
         * `Rule::$pattern` gives it.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function patternBytes(int $bytes): self
        {
        }

        /**
         * The same limits, skipping a line that names more than `owners`.
         *
         * @throws ValueError where `owners` is below 0
         */
        public function owners(int $owners): self
        {
        }

        /**
         * The same limits, refusing a path longer than `bytes`.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function pathBytes(int $bytes): self
        {
        }

        /**
         * The same limits, skipping a Forgejo line whose expression compiles to more than `bytes`.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function compiledLine(int $bytes): self
        {
        }

        /**
         * The same limits, refusing a Forgejo file whose expressions compile to more than `bytes`
         * together.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function compiled(int $bytes): self
        {
        }

        /** The most bytes of a file that are read. */
        public function mostBytes(): int
        {
        }

        /** The most lines of a file that are read. */
        public function mostLines(): int
        {
        }

        /** The most bytes of a line that is read. */
        public function mostLineBytes(): int
        {
        }

        /** The most bytes of the pattern of a line that is read. */
        public function mostPatternBytes(): int
        {
        }

        /** The most owners of a line that is read. */
        public function mostOwners(): int
        {
        }

        /** The most bytes of a path whose owners are asked for. */
        public function mostPathBytes(): int
        {
        }

        /** The most bytes one Forgejo line's expression compiles to. */
        public function mostCompiledLine(): int
        {
        }

        /** The most bytes a Forgejo file's expressions compile to together. */
        public function mostCompiled(): int
        {
        }
    }

    /**
     * A CODEOWNERS file as its forge reads it: the rules it reads, in the file's order, and the
     * lines it skips, each with its reason.
     */
    final class Codeowners
    {
        /** The forge it is read as. */
        public readonly Forge $forge;

        /**
         * The CODEOWNERS file `file`, read as `forge` reads it, within `limits`, the reader's own
         * where they are left out.
         *
         * @throws CodeownersError where the file is past its limits, and then no part of it is read
         */
        public function __construct(Forge $forge, string $file, ?Limits $limits = null)
        {
        }

        /**
         * Where `forge` looks for the file, below the repository's root, in the order it looks: the
         * first that is there is the one it reads.
         *
         * @return list<string>
         */
        public static function places(Forge $forge): array
        {
        }

        /**
         * The lines it reads, in the file's order.
         *
         * @return list<Rule>
         */
        public function rules(): array
        {
        }

        /**
         * GitLab's sections, the one before any heading, `codeowners`, first, and then in the order
         * their names are first written. Empty on GitHub and Forgejo.
         *
         * @return list<Section>
         */
        public function sections(): array
        {
        }

        /**
         * The lines it skips, in the file's order.
         *
         * @return list<Skipped>
         */
        public function skipped(): array
        {
        }

        /**
         * The rules that decide the owners of `path`, a path below the repository's root as git
         * names it: `src/lib.rs`, with no `/` before it. A path no rule decides has no owner.
         *
         * @throws CodeownersError where the path is longer than the limits match
         */
        public function owners(string $path): Ownership
        {
        }

        /**
         * The file as its forge reads it, written again: the rules alone, which read again as the
         * same forge give the same rules, sections and owners of every path, and skip no line.
         */
        public function write(): string
        {
        }
    }

    /** The rules that decide a path's owners. Only the extension makes one. */
    final class Ownership
    {
        private function __construct()
        {
        }

        /**
         * The rules, in the file's order: on GitHub the last that matches, on GitLab the last that
         * matches in each section no exemption takes it out of, and on Forgejo every one that
         * applies.
         *
         * @return list<Rule>
         */
        public function rules(): array
        {
        }

        /**
         * Every owner those rules name, each once, in the order they name them.
         *
         * @return list<Owner>
         */
        public function owners(): array
        {
        }
    }
}
