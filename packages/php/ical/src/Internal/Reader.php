<?php

declare(strict_types=1);

namespace Lunarlight\Ical\Internal;

use Lunarlight\Bytes\PcreFailed;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Ical\Component;
use Lunarlight\Ical\IcalError;
use Lunarlight\Ical\Limits;
use Lunarlight\Ical\Param;
use Lunarlight\Ical\Property;
use Lunarlight\Ical\Reason;
use SensitiveParameter;

/**
 * A file read into components, within its limits, as the Rust crate reads one.
 *
 * A line ends at `\r\n`, `\n` or a lone `\r`, and one that starts with a space or a tab continues
 * the one before it. Lines are joined before they are read as UTF-8, because some writers fold in
 * the middle of a character. Each content line is read as RFC 5545's grammar writes it: a name of
 * letters, digits and `-`, parameters each with one or more values, quoted or not, and a value, no
 * control character but the tab in any of them. Each limit is held as the file is read.
 *
 * @internal
 */
final class Reader
{
    /** The name every component outside every other has. */
    public const string CALENDAR = 'VCALENDAR';

    /** A name: letters, digits and `-`, at least one. */
    public const string NAME = '/^[A-Za-z0-9-]+$/D';

    /** A control character RFC 5545 allows in no line: any but the tab. */
    public const string CONTROL = '/[\x00-\x08\x0A-\x1F\x7F]/';

    /** @var list<array{name: string, line: int, properties: list<Property>, components: list<Component>}> */
    private array $open = [];

    /** @var list<Component> */
    private array $done = [];

    private int $components = 0;

    private int $properties = 0;

    private int $params = 0;

    private function __construct(private readonly Limits $limits) {}

    /**
     * The components outside every other that `bytes` holds, each a `VCALENDAR`, read within
     * `limits`.
     *
     * @return non-empty-list<Component>
     *
     * @throws IcalError
     * @throws PcreFailed
     */
    public static function components(#[SensitiveParameter] string $bytes, Limits $limits): array
    {
        if (\strlen($bytes) > $limits->mostBytes()) {
            throw new IcalError(Reason::TooLarge, null, $limits->mostBytes());
        }
        $reader = new self($limits);
        $most = $limits->mostLineBytes();
        $held = null;
        $number = 0;
        foreach (self::physical(str_starts_with($bytes, "\u{FEFF}") ? substr($bytes, 3) : $bytes) as $physical) {
            ++$number;
            if ($physical === '') {
                if ($held !== null) {
                    $reader->line(...$held);
                }
                $held = null;
            } elseif ($physical[0] === ' ' || $physical[0] === "\t") {
                if ($held === null) {
                    if (trim($physical, " \t") === '') {
                        continue;
                    }

                    throw new IcalError(Reason::Syntax, $number);
                }
                if (\strlen($held[0]) + \strlen($physical) - 1 > $most) {
                    throw new IcalError(Reason::LineTooLong, $held[1], $most);
                }
                $held[0] .= substr($physical, 1);
            } else {
                if ($held !== null) {
                    $reader->line(...$held);
                }
                if (\strlen($physical) > $most) {
                    throw new IcalError(Reason::LineTooLong, $number, $most);
                }
                $held = [$physical, $number];
            }
        }
        if ($held !== null) {
            $reader->line(...$held);
        }
        $open = $reader->open === [] ? null : $reader->open[\count($reader->open) - 1];
        if ($open !== null) {
            throw new IcalError(Reason::Unclosed, $open['line']);
        }

        return $reader->done === [] ? throw new IcalError(Reason::Empty) : $reader->done;
    }

    /**
     * The lines of `bytes` as they are written, each without its end: `\r\n`, `\n`, or a `\r` alone.
     * A file that ends with a line end has no line after it.
     *
     * @return list<string>
     */
    private static function physical(#[SensitiveParameter] string $bytes): array
    {
        $lines = explode("\n", str_replace(["\r\n", "\r"], "\n", $bytes));
        if ($lines[\count($lines) - 1] === '') {
            array_pop($lines);
        }

        return $lines;
    }

    /**
     * Reads one content line into the tree.
     *
     * @throws IcalError
     * @throws PcreFailed
     */
    private function line(#[SensitiveParameter] string $text, int $number): void
    {
        if (!Utf8::is($text)) {
            throw new IcalError(Reason::NotText, $number);
        }
        $property = $this->property($text, $number);
        match ($property->name()) {
            'BEGIN' => $this->begin($property->value(), $number),
            'END' => $this->end($property->value(), $number),
            default => $this->add($property, $number),
        };
    }

    /**
     * Adds `property` to the last component begun.
     *
     * @throws IcalError
     */
    private function add(Property $property, int $number): void
    {
        $last = \count($this->open) - 1;
        if ($last < 0) {
            throw new IcalError(Reason::Outside, $number);
        }
        ++$this->properties;
        if ($this->properties > $this->limits->mostProperties()) {
            throw new IcalError(Reason::TooManyProperties, $number, $this->limits->mostProperties());
        }
        $this->open[$last]['properties'][] = $property;
    }

    /**
     * Begins the component `value` names.
     *
     * @throws IcalError
     */
    private function begin(#[SensitiveParameter] string $value, int $number): void
    {
        $name = self::componentName($value, $number);
        if ($this->open === [] && $name !== self::CALENDAR) {
            throw new IcalError(Reason::NotCalendar, $number);
        }
        if (\count($this->open) >= $this->limits->mostDepth()) {
            throw new IcalError(Reason::TooDeep, $number, $this->limits->mostDepth());
        }
        ++$this->components;
        if ($this->components > $this->limits->mostComponents()) {
            throw new IcalError(Reason::TooManyComponents, $number, $this->limits->mostComponents());
        }
        $this->open[] = ['name' => $name, 'line' => $number, 'properties' => [], 'components' => []];
    }

    /**
     * Ends the component `value` names, which is the last begun.
     *
     * @throws IcalError
     */
    private function end(#[SensitiveParameter] string $value, int $number): void
    {
        $name = self::componentName($value, $number);
        $ended = array_pop($this->open);
        if ($ended === null || $ended['name'] !== $name) {
            throw new IcalError(Reason::Mismatched, $number);
        }
        $component = new Component($ended['name'], $ended['properties'], $ended['components'], $ended['line']);
        $last = \count($this->open) - 1;
        if ($last >= 0) {
            $this->open[$last]['components'][] = $component;
        } else {
            $this->done[] = $component;
        }
    }

    /**
     * The name of the component a `BEGIN` or an `END` names, in upper case. Blanks around it are
     * passed over, as a writer that leaves one after it means nothing by it.
     *
     * @throws IcalError
     */
    private static function componentName(#[SensitiveParameter] string $value, int $number): string
    {
        $name = trim($value, " \t");

        return preg_match(self::NAME, $name) === 1 ? strtoupper($name) : throw new IcalError(Reason::Syntax, $number);
    }

    /**
     * The property `text` writes, its parameter values counted.
     *
     * @throws IcalError
     */
    private function property(#[SensitiveParameter] string $text, int $number): Property
    {
        $syntax = static fn(): IcalError => new IcalError(Reason::Syntax, $number);
        $at = 0;
        $name = self::name($text, $at) ?? throw $syntax();
        $params = [];
        while (($text[$at] ?? '') === ';') {
            ++$at;
            $paramName = self::name($text, $at) ?? throw $syntax();
            if (($text[$at] ?? '') !== '=') {
                throw $syntax();
            }
            ++$at;
            $values = [];
            do {
                $values[] = Escape::paramRead(self::paramValue($text, $at) ?? throw $syntax());
                ++$this->params;
                if ($this->params > $this->limits->mostParams()) {
                    throw new IcalError(Reason::TooManyParams, $number, $this->limits->mostParams());
                }
                $more = ($text[$at] ?? '') === ',';
                $at += $more ? 1 : 0;
            } while ($more);
            $params[] = new Param(strtoupper($paramName), $values);
        }
        if (($text[$at] ?? '') !== ':') {
            throw $syntax();
        }
        $value = substr($text, $at + 1);
        if (preg_match(self::CONTROL, $value) === 1) {
            throw $syntax();
        }

        return new Property(strtoupper($name), $params, $value, $number);
    }

    /** Takes a name from `at`: letters, digits and `-`, at least one. */
    private static function name(#[SensitiveParameter] string $text, int &$at): ?string
    {
        $length = strspn($text, 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-', $at);
        if ($length === 0) {
            return null;
        }
        $name = substr($text, $at, $length);
        $at += $length;

        return $name;
    }

    /** Takes a parameter's value from `at`, quoted or not, without its quotes. */
    private static function paramValue(#[SensitiveParameter] string $text, int &$at): ?string
    {
        if (($text[$at] ?? '') === '"') {
            $end = strpos($text, '"', $at + 1);
            if ($end === false) {
                return null;
            }
            $value = substr($text, $at + 1, $end - $at - 1);
            $taken = $end + 1;
        } else {
            $length = strcspn($text, ';:,"', $at);
            if (($text[$at + $length] ?? '') === '"') {
                return null;
            }
            $value = substr($text, $at, $length);
            $taken = $at + $length;
        }
        if (preg_match(self::CONTROL, $value) === 1) {
            return null;
        }
        $at = $taken;

        return $value;
    }
}
