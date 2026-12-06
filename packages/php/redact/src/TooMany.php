<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use OverflowException;

/**
 * Why a value was not redacted: it holds more values than a redactor reads,
 * {@see Redactor::MOST_VALUES}.
 *
 * It carries nothing of the value.
 */
final class TooMany extends OverflowException
{
    /** The kind of the error, in `snake_case`: the name it has in every language. */
    public const string KIND = 'too_many';

    public function __construct()
    {
        $most = Redactor::MOST_VALUES;
        parent::__construct("the value holds more than {$most} values, which is more than is read");
    }
}
