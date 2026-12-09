<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use SensitiveParameter;

/**
 * What a path names in a text that was read: a scalar, which is replaced, or a key or an index a
 * collection on the path does not have.
 *
 * @internal
 */
final readonly class Found
{
    /**
     * @param bool $scalar whether it is a scalar; a collection missing the next step otherwise
     * @param int $start where the scalar's bytes start, or where the collection starts
     * @param int $end where the scalar's bytes end, a block scalar's at its last line that holds
     *                 anything; or where the block mapping's last member ends
     * @param string $style how the scalar is written: `plain`, `single`, `double`, `literal` or
     *                      `folded`
     * @param bool $flow whether the scalar stands inside a flow collection
     * @param bool $member whether the scalar is a mapping's value
     * @param int $depth how many steps of the path name values that are there
     * @param bool $mapping whether the collection is a mapping
     * @param bool $place whether a key can be added to it: a block mapping
     * @param int $column the column the block mapping's keys start at
     * @param int $step how far the text indents a mapping within another
     * @param bool $tagged whether the scalar is written with a tag, which a new value takes the
     *                     place of
     * @param ?int $holder the column of what holds the scalar, which a block's indentation
     *                     indicator counts from: a block mapping's keys, or the `-` of a block
     *                     sequence's item where the `-` is on the scalar's line; null where neither is
     */
    private function __construct(
        public bool $scalar,
        public int $start,
        public int $end,
        #[SensitiveParameter]
        public string $style = 'plain',
        #[SensitiveParameter]
        public string $text = '',
        public bool $flow = false,
        public bool $member = false,
        public int $depth = 0,
        public bool $mapping = false,
        public bool $place = false,
        public int $column = 0,
        public int $step = 0,
        public bool $tagged = false,
        public ?int $holder = null,
    ) {}

    /** The scalar from `start` to `end`, written in `style`, which says `text`. */
    public static function scalar(
        int $start,
        int $end,
        #[SensitiveParameter]
        string $style,
        #[SensitiveParameter]
        string $text,
        bool $flow,
        bool $member,
        bool $tagged,
        ?int $holder,
    ): self {
        return new self(true, $start, $end, $style, $text, $flow, $member, tagged: $tagged, holder: $holder);
    }

    /** The collection at `at`, on the path for `depth` steps, which does not have the next. */
    public static function missing(
        int $at,
        int $depth,
        bool $mapping,
        bool $place,
        int $column,
        int $step,
        int $end,
    ): self {
        return new self(
            false,
            $at,
            $end,
            depth: $depth,
            mapping: $mapping,
            place: $place,
            column: $column,
            step: $step,
        );
    }
}
