<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Monolog;

use Lunarlight\Redact\Redactor;
use Monolog\LogRecord;
use Monolog\Processor\ProcessorInterface;

/**
 * Removes credentials from every record of a logger: its message, its context and what
 * other processors added.
 *
 * Monolog runs the processor that was pushed last first, so push this one before those that
 * add to a record.
 */
final readonly class RedactingProcessor implements ProcessorInterface
{
    public function __construct(private Redactor $redactor = new Redactor()) {}

    public function __invoke(LogRecord $record): LogRecord
    {
        return $record->with(
            message: $this->redactor->text($record->message),
            context: $this->redacted($record->context),
            extra: $this->redacted($record->extra),
        );
    }

    /**
     * `values` without what the rules match: a redactor answers an array for an array.
     *
     * @param array<mixed> $values
     *
     * @return array<mixed>
     */
    private function redacted(array $values): array
    {
        $redacted = $this->redactor->value($values);
        \assert(\is_array($redacted));

        return $redacted;
    }
}
