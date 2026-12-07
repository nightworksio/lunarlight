<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use InvalidArgumentException;
use SensitiveParameter;

/**
 * A message, or a `Plural-Forms` header, that cannot be read. Its message names the first
 * error.
 */
final class Unreadable extends InvalidArgumentException
{
    /**
     * @internal
     *
     * @param list<array{end: int, kind: string, start: int}> $errors every error, each its kind
     *                                                                and its place: the first
     *                                                                byte it is about in UTF-8,
     *                                                                and the one after the last
     */
    public function __construct(string $message, #[SensitiveParameter] public readonly array $errors)
    {
        parent::__construct($message);
    }
}
