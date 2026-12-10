<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\PcreFailed;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A property: its name, its parameters, and its value as it is written.
 *
 * A dump shows its name, its parameters' names and its line alone: its value is held in a
 * `SensitiveParameterValue` and read through {@see Property::value()}.
 */
final readonly class Property
{
    /** Its value as it is written, out of every dump's reach. */
    private SensitiveParameterValue $value;

    /**
     * @param list<Param> $params
     *
     * @internal
     */
    public function __construct(
        private string $name,
        #[SensitiveParameter]
        private array $params,
        #[SensitiveParameter]
        string $value,
        private ?int $line = null,
    ) {
        $this->value = new SensitiveParameterValue($value);
    }

    /**
     * The property `name` with `value` written as it is: a URL, a code such as `PUBLISH`, a
     * recurrence rule, or a value already escaped. {@see Calendar::write()} refuses one that holds a
     * control character but the tab, as it would end its line early.
     */
    public static function raw(string $name, #[SensitiveParameter] string $value): self
    {
        return new self(strtoupper($name), [], $value);
    }

    /**
     * The property `name` with the text `text`, escaped as {@see Text::escaped()} escapes it, so
     * that it never ends its line.
     *
     * @throws PcreFailed
     */
    public static function text(string $name, #[SensitiveParameter] string $text): self
    {
        return self::raw($name, Text::escaped($text));
    }

    /**
     * The property `name` with a list of texts, each escaped, `,` between them, as `CATEGORIES` holds
     * them.
     *
     * @param list<string> $texts
     *
     * @throws PcreFailed
     */
    public static function texts(string $name, #[SensitiveParameter] array $texts): self
    {
        return self::raw($name, implode(',', Lists::map(Text::escaped(...), $texts)));
    }

    /**
     * The same property with the parameter `name` and its `values` after the parameters it has.
     * Each value is written as RFC 6868 writes it, and quoted where it must be, so none ends its line
     * or its parameter.
     *
     * @param list<string> $values
     */
    public function withParam(string $name, #[SensitiveParameter] array $values): self
    {
        return new self(
            $this->name,
            [...$this->params, new Param(strtoupper($name), $values)],
            $this->value(),
            $this->line,
        );
    }

    /** Its name, in upper case. */
    public function name(): string
    {
        return $this->name;
    }

    /**
     * Its parameters, in the order they are written.
     *
     * @return list<Param>
     */
    public function params(): array
    {
        return $this->params;
    }

    /** Its first parameter named `name`, in any case. */
    public function findParam(string $name): ?Param
    {
        return Lists::find($this->params, static fn(Param $param): bool => strcasecmp($param->name(), $name) === 0);
    }

    /** Its value as it is written, escapes and all. */
    public function value(): string
    {
        /** @var string */
        return $this->value->getValue();
    }

    /**
     * Its value read as a text, its escapes taken out.
     *
     * @throws PcreFailed
     */
    public function asText(): string
    {
        return Text::unescaped($this->value());
    }

    /**
     * Its value read as a list of texts, cut at each `,` that is not escaped, each with its escapes
     * taken out.
     *
     * @return list<string>
     *
     * @throws PcreFailed
     */
    public function asTexts(): array
    {
        $value = $this->value();
        $parts = [];
        $start = 0;
        $length = \strlen($value);
        for ($at = 0; $at < $length; ++$at) {
            if ($value[$at] === '\\') {
                ++$at;
            } elseif ($value[$at] === ',') {
                $parts[] = substr($value, $start, $at - $start);
                $start = $at + 1;
            }
        }
        $parts[] = substr($value, $start);

        return Lists::map(Text::unescaped(...), $parts);
    }

    /** The line it was read from, counted from one; `null` for one that was made rather than read. */
    public function line(): ?int
    {
        return $this->line;
    }

    /**
     * Its name, its parameters' names and its line, never its value or what a parameter says.
     *
     * @return array{name: string, params: list<string>, line: ?int}
     */
    public function __debugInfo(): array
    {
        return [
            'name' => $this->name,
            'params' => Lists::map(static fn(Param $param): string => $param->name(), $this->params),
            'line' => $this->line,
        ];
    }
}
