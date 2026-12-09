<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** What keeping a comment came to: the comment, and what was done to it. */
final readonly class Kept
{
    /** No comment carried the marker, and this one was made. */
    public const string MADE = 'made';

    /** This comment carried the marker, and was edited to the text. */
    public const string EDITED = 'edited';

    /** This comment carried the marker and held the text already, and was left as it was. */
    public const string UNCHANGED = 'unchanged';

    /**
     * @param self::MADE|self::EDITED|self::UNCHANGED $name
     *
     * @internal
     */
    public function __construct(private string $name, private Comment $comment) {}

    /** The comment, as it is now. */
    public function comment(): Comment
    {
        return $this->comment;
    }

    /**
     * What was done, as each language writes it: `made`, `edited` or `unchanged`.
     *
     * @return self::MADE|self::EDITED|self::UNCHANGED
     */
    public function name(): string
    {
        return $this->name;
    }
}
