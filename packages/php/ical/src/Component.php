<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * A component: its name, its properties and the components it holds, each in the order they are
 * written.
 *
 * What a file says is held as it is written, a value escaped as it was, so a component that
 * nothing here types, a `VTODO` or an `X-` component, is read and written again whole. Names are
 * held in upper case, as RFC 5545 reads them in any.
 */
final readonly class Component
{
    /** Its name, in upper case. */
    private string $name;

    /**
     * An empty component named `name`, such as `VEVENT`.
     *
     * @param list<Property> $properties
     * @param list<Component> $components
     */
    public function __construct(
        string $name,
        #[SensitiveParameter]
        private array $properties = [],
        #[SensitiveParameter]
        private array $components = [],
        private ?int $line = null,
    ) {
        $this->name = strtoupper($name);
    }

    /** The same component with `property` after its properties. */
    public function withProperty(Property $property): self
    {
        return new self($this->name, [...$this->properties, $property], $this->components, $this->line);
    }

    /** The same component with `component` after the components it holds. */
    public function withComponent(self $component): self
    {
        return new self($this->name, $this->properties, [...$this->components, $component], $this->line);
    }

    /** Its name, in upper case. */
    public function name(): string
    {
        return $this->name;
    }

    /** @return list<Property> its properties, in the order they are written */
    public function properties(): array
    {
        return $this->properties;
    }

    /** Its first property named `name`, in any case. */
    public function find(string $name): ?Property
    {
        return Lists::find(
            $this->properties,
            static fn(Property $property): bool => strcasecmp($property->name(), $name) === 0,
        );
    }

    /** @return list<Property> every property named `name`, in any case, in order */
    public function findAll(string $name): array
    {
        return array_values(Lists::filter(
            $this->properties,
            static fn(Property $property): bool => strcasecmp($property->name(), $name) === 0,
        ));
    }

    /** @return list<Component> the components it holds, in the order they are written */
    public function components(): array
    {
        return $this->components;
    }

    /** The line its `BEGIN` was read from, counted from one; `null` for one that was made rather than read. */
    public function line(): ?int
    {
        return $this->line;
    }

    /**
     * Its name, how many properties and components it holds, and its line, never what a property
     * says.
     *
     * @return array{name: string, properties: int, components: int, line: ?int}
     */
    public function __debugInfo(): array
    {
        return [
            'name' => $this->name,
            'properties' => \count($this->properties),
            'components' => \count($this->components),
            'line' => $this->line,
        ];
    }
}
