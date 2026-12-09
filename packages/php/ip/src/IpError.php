<?php

declare(strict_types=1);

namespace Lunarlight\Ip;

use RuntimeException;

/**
 * Why a text is not an address or a range.
 *
 * It is the kind of fault and nothing else: it holds nothing of the text, so it may be printed
 * wherever the text may not.
 */
final class IpError extends RuntimeException
{
    /** @internal */
    public function __construct(
        /** What is wrong. */
        public readonly Reason $reason,
    ) {
        parent::__construct($reason->says());
    }

    /** What is wrong, in `snake_case`: the name of the {@see IpError::reason()}, the same in every language. */
    public function kind(): string
    {
        return $this->reason->value;
    }

    /** What is wrong. */
    public function reason(): Reason
    {
        return $this->reason;
    }
}
