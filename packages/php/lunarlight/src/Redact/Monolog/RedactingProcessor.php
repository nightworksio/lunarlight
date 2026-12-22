<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Monolog;

use Error;
use Exception;
use Lunarlight\Redact\Redactor;
use Monolog\LogRecord;
use Monolog\Processor\ProcessorInterface;
use ReflectionProperty;
use Throwable;

/**
 * Removes credentials from every record of a logger: its message, its context and what
 * other processors added.
 *
 * Monolog runs the processor that was pushed last first, so push this one before those that
 * add to a record.
 *
 * A Throwable at the top of the context or of what was added, as `context['exception']`, stays
 * the object it is, so that a handler that reports exceptions and a formatter that writes a
 * trace still read its class, its code, its file, its line and its frames. Its message, the
 * arguments of its frames and those of each exception before it are redacted in place: no copy
 * of a Throwable can be made, and every handler reads the record after this, so an exception
 * logged and then shown elsewhere is shown redacted there too.
 *
 * A log call never throws for what it is handed: a value the redactor refuses, as one of more
 * values than it reads, is written as its marker, and a frame's arguments it refuses are left
 * out.
 */
final readonly class RedactingProcessor implements ProcessorInterface
{
    public function __construct(private Redactor $redactor = new Redactor())
    {
    }

    public function __invoke(LogRecord $record): LogRecord
    {
        return $record->with(
            message: $this->text($record->message),
            context: $this->redacted($record->context),
            extra: $this->redacted($record->extra),
        );
    }

    /**
     * `values` without what the rules match, each field read on its own, so that one the
     * redactor refuses is its marker and the others are kept.
     *
     * @param array<mixed> $values
     *
     * @return array<mixed>
     */
    private function redacted(array $values): array
    {
        $redacted = [];
        foreach ($values as $key => $value) {
            $field = $value instanceof Throwable
                ? [$this->key($key) => $this->thrown($value)]
                : $this->field($key, $value);
            foreach ($field as $name => $kept) {
                // Two keys that come out the same leave nothing under them, as the redactor
                // leaves two fields of one value: which was whose cannot be said.
                $redacted[$name] = \array_key_exists($name, $redacted) ? $this->marker() : $kept;
            }
        }

        return $redacted;
    }

    /**
     * The field `key` of `value` as the redactor answers it, or its marker under the key where
     * the redactor refuses it.
     *
     * @return array<mixed>
     */
    private function field(int|string $key, mixed $value): array
    {
        try {
            $field = $this->redactor->value([$key => $value]);
        } catch (Throwable) {
            return [$this->key($key) => $this->marker()];
        }
        \assert(\is_array($field));

        return $field;
    }

    /** `key` as a key the record is written with: a name may be the very token it is about. */
    private function key(int|string $key): int|string
    {
        return \is_int($key) ? $key : $this->text($key);
    }

    /**
     * `thrown`, the same object, with its message and its frames' arguments redacted, and
     * those of each exception before it.
     */
    private function thrown(Throwable $thrown): Throwable
    {
        for ($each = $thrown; $each !== null; $each = $each->getPrevious()) {
            // A Throwable is an Exception or an Error, each of which declares its own.
            $declared = $each instanceof Exception ? Exception::class : Error::class;
            new ReflectionProperty($declared, 'message')->setValue($each, $this->text($each->getMessage()));
            $frames = array_map($this->frame(...), $each->getTrace());
            new ReflectionProperty($declared, 'trace')->setValue($each, $frames);
        }

        return $thrown;
    }

    /**
     * `frame` with its arguments redacted, or without them where the redactor refuses them.
     *
     * @param array<string, mixed> $frame
     *
     * @return array<string, mixed>
     */
    private function frame(array $frame): array
    {
        if (!\array_key_exists('args', $frame)) {
            return $frame;
        }
        try {
            $frame['args'] = $this->redactor->value($frame['args']);
        } catch (Throwable) {
            unset($frame['args']);
        }

        return $frame;
    }

    /** `text` without what the rules match, or the marker where the redactor refuses it. */
    private function text(string $text): string
    {
        try {
            return $this->redactor->text($text);
        } catch (Throwable) {
            return $this->marker();
        }
    }

    /** What the redactor writes in place of what it removes. */
    private function marker(): string
    {
        return $this->redactor->__debugInfo()['marker'];
    }
}
