<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

/**
 * How much of a CODEOWNERS file is read, and how long a path may be. Each method answers new
 * limits.
 *
 * Anyone who can push to a branch writes its CODEOWNERS file, so a reader takes it as a
 * stranger's text: each bound is checked before the work it bounds is done. A file past its
 * bytes or its lines is refused whole rather than read in part, because a part read under "the
 * last match wins" can give a path owners the forge does not. A line past a line's bounds is
 * skipped, with its reason, as a forge skips a line it cannot read.
 *
 * A Forgejo expression's compiled size is counted in this package's own measure, 16 bytes for
 * each instruction of the automaton it is matched by, which is not the measure of the Rust
 * crate's engine: the same limit takes about the same expressions, not exactly the same.
 */
final readonly class Limits
{
    /** 3 MiB of file, GitHub's own limit, past which GitHub does not read the file either. */
    public const int BYTES = 3 * 1024 * 1024;

    /** 4000 lines, as each line is asked about each path. */
    public const int LINES = 4000;

    /** 4096 bytes of a line, the most a glob holds. */
    public const int LINE_BYTES = 4096;

    /** 100 owners on a line, each of whom a forge asks for a review. */
    public const int OWNERS = 100;

    /** 4096 bytes of a path, the longest Linux takes. */
    public const int PATH_BYTES = 4096;

    /**
     * 256 KiB that one Forgejo line's expression compiles to: a short expression still grows
     * large, by a counted repetition such as `a{1000}`.
     */
    public const int COMPILED_LINE = 256 * 1024;

    /** 16 MiB that a Forgejo file's expressions compile to together. */
    public const int COMPILED = 16 * 1024 * 1024;

    /** The bounds a caller gets unless it sets its own: each of the constants here. */
    public function __construct(
        private int $bytes = self::BYTES,
        private int $lines = self::LINES,
        private int $lineBytes = self::LINE_BYTES,
        private int $owners = self::OWNERS,
        private int $pathBytes = self::PATH_BYTES,
        private int $compiledLine = self::COMPILED_LINE,
        private int $compiled = self::COMPILED,
    ) {}

    /** The bounds a caller gets unless it sets its own. */
    public static function new(): self
    {
        return new self();
    }

    /** The same limits, reading at most `bytes` of a file. */
    public function bytes(int $bytes): self
    {
        return new self(
            $bytes,
            $this->lines,
            $this->lineBytes,
            $this->owners,
            $this->pathBytes,
            $this->compiledLine,
            $this->compiled,
        );
    }

    /** The same limits, reading at most `lines` of a file. */
    public function lines(int $lines): self
    {
        return new self(
            $this->bytes,
            $lines,
            $this->lineBytes,
            $this->owners,
            $this->pathBytes,
            $this->compiledLine,
            $this->compiled,
        );
    }

    /** The same limits, reading at most `bytes` of one line, its line end left out. */
    public function lineBytes(int $bytes): self
    {
        return new self(
            $this->bytes,
            $this->lines,
            $bytes,
            $this->owners,
            $this->pathBytes,
            $this->compiledLine,
            $this->compiled,
        );
    }

    /** The same limits, reading at most `owners` on one line, or one GitLab heading. */
    public function owners(int $owners): self
    {
        return new self(
            $this->bytes,
            $this->lines,
            $this->lineBytes,
            $owners,
            $this->pathBytes,
            $this->compiledLine,
            $this->compiled,
        );
    }

    /** The same limits, asking for the owners of a path of at most `bytes`. */
    public function pathBytes(int $bytes): self
    {
        return new self(
            $this->bytes,
            $this->lines,
            $this->lineBytes,
            $this->owners,
            $bytes,
            $this->compiledLine,
            $this->compiled,
        );
    }

    /** The same limits, one Forgejo line's expression compiling to at most `bytes`. */
    public function compiledLine(int $bytes): self
    {
        return new self(
            $this->bytes,
            $this->lines,
            $this->lineBytes,
            $this->owners,
            $this->pathBytes,
            $bytes,
            $this->compiled,
        );
    }

    /** The same limits, a Forgejo file's expressions compiling to at most `bytes` together. */
    public function compiled(int $bytes): self
    {
        return new self(
            $this->bytes,
            $this->lines,
            $this->lineBytes,
            $this->owners,
            $this->pathBytes,
            $this->compiledLine,
            $bytes,
        );
    }

    /** The most bytes of a file that are read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The most lines of a file that are read. */
    public function mostLines(): int
    {
        return $this->lines;
    }

    /** The most bytes of one line that are read. */
    public function mostLineBytes(): int
    {
        return $this->lineBytes;
    }

    /** The most owners one line names. */
    public function mostOwners(): int
    {
        return $this->owners;
    }

    /** The most bytes of a path whose owners are asked for. */
    public function mostPathBytes(): int
    {
        return $this->pathBytes;
    }

    /** The most bytes one Forgejo line's expression compiles to. */
    public function mostCompiledLine(): int
    {
        return $this->compiledLine;
    }

    /** The most bytes a Forgejo file's expressions compile to together. */
    public function mostCompiled(): int
    {
        return $this->compiled;
    }
}
