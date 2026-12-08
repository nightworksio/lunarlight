<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use Lunarlight\Bytes\Extension;
use Lunarlight\Native\Redact\Alike as NativeAlike;
use Lunarlight\Redact\Internal\Comparison;
use SensitiveParameter;
use TypeError;

/**
 * Which values are held to their shape alone, where a recorded body is compared with what was
 * taken again.
 *
 * An id the service minted, or the moment it answered, differs every time, and a test that
 * compares them as text fails every time. So such a value is held to its shape alone: a UUID
 * stands for any UUID, a moment for any moment. The same holds inside a string that holds JSON,
 * which a service writes where it stores a document of its own.
 *
 * Made with nothing, it holds a UUID, 32 hexadecimal digits and an RFC 3339 moment to their
 * shapes, which are the values a service most often makes afresh. {@see self::exact()} holds
 * every value to itself.
 *
 * Where ext-lunarlight of this version is loaded, the extension compares two values, unless one
 * of them is no JSON it reads: a text that is not UTF-8, a number that is not finite, an object
 * that is no `stdClass`, or lists and objects more than 128 deep.
 */
final readonly class Alike
{
    /** @var list<int> the lengths of the runs of hexadecimal digits that are held to their shape */
    private array $hex;

    /** What compares two values, where the extension does. */
    private ?NativeAlike $native;

    /** @param list<int> $hex */
    public function __construct(
        private bool $uuids = true,
        #[SensitiveParameter]
        array $hex = [32],
        private bool $moments = true,
    ) {
        $this->hex = $hex;
        $this->native = Extension::answers('redact') ? new NativeAlike($uuids, $hex, $moments) : null;
    }

    /** Every value held to itself. */
    public static function exact(): self
    {
        return new self(false, [], false);
    }

    /**
     * The same, holding a UUID, hyphenated, to its shape: 8, 4, 4, 4 and 12 hexadecimal digits of
     * either case, of any version.
     */
    public function uuids(): self
    {
        return new self(true, $this->hex, $this->moments);
    }

    /**
     * The same, holding a text of `digits` hexadecimal digits of either case to its shape. A run
     * of another length is another shape.
     */
    public function hex(int $digits): self
    {
        return new self($this->uuids, [...$this->hex, $digits], $this->moments);
    }

    /**
     * The same, holding a moment as RFC 3339 writes one to its shape: a date, `T`, a time to the
     * second with a fraction or none, and `Z` or an offset, whichever offset it is at.
     */
    public function moments(): self
    {
        return new self($this->uuids, $this->hex, true);
    }

    /**
     * Where `taken` first differs from `held`, or nothing where they are alike.
     *
     * Both are JSON as `json_decode` answers it without `associative`: an object is a
     * `stdClass`, or an array that is no list. They are alike where each value is the same, but
     * for a text of a shape in both, and a text that holds a JSON list or object in both whose
     * documents are alike. A number is the same number however it is written: `1` and `1.0` are
     * alike. An object's members are compared in the order of their names, by their bytes, and a
     * list's items in their order, so the first difference is the same in every language.
     *
     * A value is read with a stack of its own, however deep it is.
     */
    public function difference(#[SensitiveParameter] mixed $held, #[SensitiveParameter] mixed $taken): ?Difference
    {
        if ($this->native !== null) {
            try {
                $pointers = $this->native->difference($held, $taken);

                return $pointers === null ? null : new Difference($pointers);
            } catch (TypeError) {
                // The extension reads JSON, and the values are none it reads.
            }
        }
        $pointers = new Comparison($this->uuids, $this->hex, $this->moments)->first($held, $taken);

        return $pointers === null ? null : new Difference($pointers);
    }
}
