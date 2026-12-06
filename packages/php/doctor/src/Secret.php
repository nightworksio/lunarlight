<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

use JsonSerializable;
use LogicException;
use SensitiveParameter;
use SensitiveParameterValue;
use Stringable;

/**
 * A credential a check saw, which is shown wherever a value would be as `[REDACTED]`, or as
 * `[REDACTED:NAME]` where it has a name, so a reader can tell which one it was.
 *
 * Printing it, dumping it and encoding it as JSON all write the redaction, and it cannot be
 * serialised. The value is held in a `SensitiveParameterValue`, so that even `var_export` and a
 * cast to an array, which read past `__debugInfo`, do not write it. {@see Secret::expose()} is
 * the only way out.
 */
final readonly class Secret implements JsonSerializable, Stringable
{
    public const string REDACTED = '[REDACTED]';

    private SensitiveParameterValue $value;

    private function __construct(
        /** What it is called where it is shown, or null where it has no name. */
        public ?string $name,
        #[SensitiveParameter]
        string $value,
    ) {
        $this->value = new SensitiveParameterValue($value);
    }

    public static function of(#[SensitiveParameter] string $value): self
    {
        return new self(null, $value);
    }

    public static function named(string $name, #[SensitiveParameter] string $value): self
    {
        return new self($name, $value);
    }

    /** The value itself, for the one place that has to send it. */
    public function expose(): string
    {
        /** @var string */
        return $this->value->getValue();
    }

    public function __toString(): string
    {
        return $this->name === null ? self::REDACTED : "[REDACTED:{$this->name}]";
    }

    public function jsonSerialize(): string
    {
        return (string) $this;
    }

    /** @return array{name: ?string, value: string} */
    public function __debugInfo(): array
    {
        return ['name' => $this->name, 'value' => (string) $this];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a secret is not serialised: expose it where it has to be sent');
    }
}
