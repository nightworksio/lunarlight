<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use RuntimeException;

/**
 * Why a calendar was refused, and where.
 *
 * It holds nothing of the file: a value may be anything its author wrote, a credential included,
 * and an error is the thing most often printed. Its line says where to look instead.
 */
final class IcalError extends RuntimeException
{
    /** @internal */
    public function __construct(
        /** What is wrong. */
        public readonly Reason $reason,
        private readonly ?int $onLine = null,
        private readonly ?int $limit = null,
    ) {
        $unit = match ($reason) {
            Reason::TooManyComponents => 'components',
            Reason::TooManyProperties => 'properties',
            Reason::TooManyParams => 'values',
            Reason::TooDeep => 'levels',
            default => 'bytes',
        };
        parent::__construct(
            ($onLine === null ? '' : "line {$onLine}: ") . $reason->says()
            . ($limit === null ? '' : ", which is {$limit} {$unit}"),
        );
    }

    /**
     * The line it is on, counted from one: the line the content line that is refused starts on,
     * before its folds are joined. `null` for what is about the whole file, and for every refusal
     * to write.
     */
    public function line(): ?int
    {
        return $this->onLine;
    }

    /** The limit the file passed, for a reason that is one. */
    public function most(): ?int
    {
        return $this->limit;
    }

    /** What is wrong, in `snake_case`: the name of the {@see IcalError::reason()}, the same in every language. */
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
