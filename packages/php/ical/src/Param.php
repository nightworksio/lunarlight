<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A parameter of a property: its name and its values, as RFC 6868 reads them, quotes taken off.
 *
 * A dump shows its values by their count alone: they are held in a `SensitiveParameterValue` and
 * read through {@see Param::values()}.
 */
final readonly class Param
{
    /** Its values, out of every dump's reach. */
    private SensitiveParameterValue $values;

    /**
     * @param list<string> $values
     *
     * @internal
     */
    public function __construct(
        private string $name,
        #[SensitiveParameter]
        array $values,
    ) {
        $this->values = new SensitiveParameterValue($values);
    }

    /** Its name, in upper case. */
    public function name(): string
    {
        return $this->name;
    }

    /**
     * Its values, in the order they are written. A parameter read has at least one, which may be
     * empty.
     *
     * @return list<string>
     */
    public function values(): array
    {
        /** @var list<string> */
        return $this->values->getValue();
    }

    /** Its first value. */
    public function value(): string
    {
        return $this->values()[0] ?? '';
    }

    /**
     * Its name and how many values it has, never what they say.
     *
     * @return array{name: string, values: int}
     */
    public function __debugInfo(): array
    {
        return ['name' => $this->name, 'values' => \count($this->values())];
    }
}
