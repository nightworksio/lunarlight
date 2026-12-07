<?php

declare(strict_types=1);

namespace Lunarlight\Statement;

use UnexpectedValueException;

/**
 * A file that cannot be read. Its message says where, by a line counted from one or by a limit,
 * and never what the file holds.
 */
final class Unreadable extends UnexpectedValueException
{
    /**
     * @internal
     *
     * @param string $kind the name of the refusal in every language, in `snake_case`, such as
     *                     `malformed`
     */
    public function __construct(string $message, public readonly string $kind)
    {
        parent::__construct($message);
    }
}
