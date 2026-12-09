<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use InvalidArgumentException;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A value of an INI file, as `QSettings` reads it, as the Rust crate's `ini::Value` holds it: text,
 * a list, bytes, a geometry, no value, or Qt's binary stream kept as written. What it holds is kept
 * where no dump shows it: a setting may be a credential.
 */
final readonly class IniValue
{
    private SensitiveParameterValue $held;

    /**
     * @param 'text'|'list'|'bytes'|'rect'|'size'|'point'|'invalid'|'kept' $kind
     * @param string|list<IniValue>|list<int>|null $held
     */
    private function __construct(
        /** `text`, `list`, `bytes`, `rect`, `size`, `point`, `invalid` or `kept`. */
        public string $kind,
        #[SensitiveParameter]
        string|array|null $held = null,
    ) {
        $this->held = new SensitiveParameterValue($held);
    }

    /** Text. */
    public static function text(#[SensitiveParameter] string $text): self
    {
        return new self('text', $text);
    }

    /**
     * A list, each item a value of its own. Qt writes a list of one item as that item alone.
     *
     * @param list<IniValue> $items
     */
    public static function list(#[SensitiveParameter] array $items): self
    {
        return new self('list', $items);
    }

    /** `@ByteArray(…)`: the bytes. */
    public static function bytes(#[SensitiveParameter] string $bytes): self
    {
        return new self('bytes', $bytes);
    }

    /**
     * `@Rect(x y width height)`.
     *
     * @throws InvalidArgumentException for a number 32 bits do not hold, as Qt's do not
     */
    public static function rect(int $x, int $y, int $width, int $height): self
    {
        return new self('rect', self::held($x, $y, $width, $height));
    }

    /**
     * `@Size(width height)`.
     *
     * @throws InvalidArgumentException for a number 32 bits do not hold, as Qt's do not
     */
    public static function size(int $width, int $height): self
    {
        return new self('size', self::held($width, $height));
    }

    /**
     * `@Point(x y)`.
     *
     * @throws InvalidArgumentException for a number 32 bits do not hold, as Qt's do not
     */
    public static function point(int $x, int $y): self
    {
        return new self('point', self::held($x, $y));
    }

    /**
     * The numbers of a geometry, each of which Qt holds in 32 bits, as the Rust crate does.
     *
     * @return list<int>
     *
     * @throws InvalidArgumentException for one 32 bits do not hold
     */
    private static function held(int ...$numbers): array
    {
        foreach ($numbers as $number) {
            if ($number < -2_147_483_648 || $number > 2_147_483_647) {
                throw new InvalidArgumentException('a number of a geometry is held in 32 bits');
            }
        }

        return array_values($numbers);
    }

    /** `@Invalid()`, no value, which Qt also writes for an empty list. */
    public static function invalid(): self
    {
        return new self('invalid');
    }

    /** `@Variant(…)` or `@DateTime(…)`, Qt's binary stream: the text it reads as. */
    public static function kept(#[SensitiveParameter] string $text): self
    {
        return new self('kept', $text);
    }

    /** The text of a `text` or a `kept` value, or the bytes of a `bytes` one; null for any other. */
    public function said(): ?string
    {
        $held = $this->held->getValue();

        return \is_string($held) ? $held : null;
    }

    /**
     * The items of a list; none for any other value.
     *
     * @return list<IniValue>
     */
    public function items(): array
    {
        $held = $this->held->getValue();

        if ($this->kind !== 'list' || !\is_array($held)) {
            return [];
        }

        return array_values(array_filter($held, static fn(
            #[SensitiveParameter]
            mixed $item,
        ): bool => $item instanceof self));
    }

    /**
     * The numbers of a geometry, in the order Qt writes them; none for any other value.
     *
     * @return list<int>
     */
    public function numbers(): array
    {
        $held = $this->held->getValue();

        $geometry = \in_array($this->kind, ['rect', 'size', 'point'], true);

        return $geometry && \is_array($held) ? array_values(array_filter($held, \is_int(...))) : [];
    }

    /** @return array{kind: string} */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind];
    }
}
