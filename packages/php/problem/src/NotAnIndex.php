<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use InvalidArgumentException;
use SensitiveParameter;
use Throwable;

/** Text that holds no error index of the version read here. */
final class NotAnIndex extends InvalidArgumentException
{
    /** @internal */
    public function __construct(string $reason, #[SensitiveParameter] ?Throwable $previous = null)
    {
        parent::__construct("this is not an error index: {$reason}", previous: $previous);
    }
}
