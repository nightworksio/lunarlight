<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * A scalar that may yet be a key: `a` in `a: b` is read before the `:` that makes it one, so its
 * token is held, and a key put in front of it once the `:` comes.
 *
 * @internal
 */
final class SimpleKey
{
    public function __construct(
        /** Whether the token may still be a key. */
        public bool $possible,
        /** Whether the token must be a key, so that its not being one is an error. */
        public bool $required,
        /** The number of the token, counted over those handed out and those held. */
        public int $tokenNumber,
        public Marker $mark,
    ) {}

    /** A key that is no key, before the text. */
    public static function none(): self
    {
        return new self(false, false, 0, new Marker(0, 0, 0));
    }
}
