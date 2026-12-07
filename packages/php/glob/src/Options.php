<?php

declare(strict_types=1);

namespace Lunarlight\Glob;

/**
 * How a glob is read. {@see Options::new()} reads a path glob, whose `**` segment crosses
 * directories and which may name any path, and in which `[` and `\` stand for themselves. Each
 * method answers new options.
 */
final readonly class Options
{
    public function __construct(
        /**
         * Whether a segment that is `**` alone stands for any number of segments. Without it, `**`
         * is a `*` like any other run of stars, and a path matches only where it has as many
         * segments as the glob: what a pattern over a claim such as `org/repo` wants, where `org/*`
         * must never take `org/a/b`.
         */
        public bool $deep = true,
        /**
         * Whether the glob is kept below its root: it is refused where it names a path that
         * leaves it, as {@see Glob::staysBelow()} says, and it matches no path that leaves it,
         * whatever its wildcards would take.
         */
        public bool $confined = false,
        /**
         * Whether `[...]` is a class: any one character of a segment that is among its members,
         * or, where `!` or `^` opens it, any one that is not. A member is a character or a range
         * such as `a-z`; a `]` right after the opening, or after its `!` or `^`, is a member, and
         * so is a `-` first or last. A range is by Unicode scalar value, and one whose end is
         * below its start holds nothing. A class never takes a `/`, negated or not, and ends
         * within its segment: a `[` that its segment never closes stands for itself. Off by
         * default, so that a glob means the same to every reader that does not ask for classes,
         * and a name with brackets in it is matched as it is written.
         */
        public bool $classes = false,
        /**
         * Whether a `\` takes the character after it as itself, so that `\*` is a star and `\[` a
         * bracket, inside a class too. A `\` that ends its segment escapes nothing and stands for
         * itself: a `/` is always a separator. Off by default, so that `\` is a character like
         * any other. A confined glob refuses every `\`, as a path that stays below its root holds
         * none.
         */
        public bool $escapes = false,
    ) {}

    /** A path glob: `**` as a whole segment crosses directories, and the glob may name a path outside its root. */
    public static function new(): self
    {
        return new self();
    }

    /** The same options, `**` as a whole segment crossing directories or not. */
    public function deep(bool $deep): self
    {
        return new self($deep, $this->confined, $this->classes, $this->escapes);
    }

    /** The same options, the glob kept below its root or not. */
    public function confined(bool $confined): self
    {
        return new self($this->deep, $confined, $this->classes, $this->escapes);
    }

    /** The same options, `[...]` read as a class or not. */
    public function classes(bool $classes): self
    {
        return new self($this->deep, $this->confined, $classes, $this->escapes);
    }

    /** The same options, `\` read as an escape or not. */
    public function escapes(bool $escapes): self
    {
        return new self($this->deep, $this->confined, $this->classes, $escapes);
    }
}
