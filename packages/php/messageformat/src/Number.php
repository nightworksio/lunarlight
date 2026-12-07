<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Utf8;
use Lunarlight\MessageFormat\Internal\Decimal;
use Lunarlight\Native\MessageFormat\Number as NativeNumber;
use SensitiveParameter;
use Stringable;
use ValueError;

/**
 * A number exactly as it was written, so that `1.0` stays `1.0` on its way through PHP: a
 * float would round it, and a language may have another form of a word for 1.0 than for 1.
 * It is read as MF2 writes a number, so `-1.5` and `1e6` are numbers, and `01`, `.5` and `+1`
 * are not.
 */
final class Number implements Stringable
{
    private ?Decimal $decimal = null;

    private ?NativeNumber $native = null;

    private function __construct(#[SensitiveParameter] private readonly string $text) {}

    /**
     * The number `text` writes.
     *
     * @throws ValueError where it is no number, or has more than 400 digits before or after its point
     */
    public static function of(#[SensitiveParameter] string $text): self
    {
        if (Extension::answers('messageformat') && Utf8::is($text)) {
            $native = new NativeNumber($text);
            $number = new self((string) $native);
            $number->native = $native;

            return $number;
        }
        $decimal = Decimal::number($text) ?? throw new ValueError(Utf8::lossy($text) . ' is not a number');

        return self::decimal($decimal);
    }

    /** @internal A number the package's own engine holds. */
    public static function decimal(Decimal $decimal): self
    {
        $number = new self((string) $decimal);
        $number->decimal = $decimal;

        return $number;
    }

    /** @internal A number the extension holds. */
    public static function fromNative(NativeNumber $native): self
    {
        $number = new self((string) $native);
        $number->native = $native;

        return $number;
    }

    /** @internal The number, as the package's own engine holds it. */
    public function own(): Decimal
    {
        return $this->decimal ??= Decimal::number($this->text) ?? new Decimal();
    }

    /** @internal The number, as the extension holds it. */
    public function native(): NativeNumber
    {
        return $this->native ??= new NativeNumber($this->text);
    }

    /** The number, as it is written: `1e3` as `1000`. */
    public function __toString(): string
    {
        return $this->text;
    }
}
