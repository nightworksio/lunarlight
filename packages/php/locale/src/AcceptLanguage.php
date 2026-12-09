<?php

declare(strict_types=1);

namespace Lunarlight\Locale;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Extension;
use Lunarlight\Native\Locale\AcceptLanguage as NativeAcceptLanguage;
use SensitiveParameter;

/**
 * What an `Accept-Language` header asks for (RFC 9110, 12.5.4).
 *
 * Where ext-lunarlight of this version is loaded, the extension reads the header and chooses.
 */
final readonly class AcceptLanguage
{
    /** How many entries of a header are read: a browser sends a few, and a stranger sends any. */
    public const int MOST_ENTRIES = 32;

    /**
     * @param list<Range> $ranges
     * @param list<Range> $refused
     */
    private function __construct(
        #[SensitiveParameter]
        private array $ranges,
        #[SensitiveParameter]
        private array $refused,
        private ?NativeAcceptLanguage $native = null,
    ) {}

    /**
     * Reads the value of the header. When it was sent more than once, the values are joined
     * with a comma first.
     *
     * An entry that cannot be read is passed over, as is everything after the first
     * {@see AcceptLanguage::MOST_ENTRIES}, the empty ones counted: a request is not refused for the
     * language it asks for.
     */
    public static function read(#[SensitiveParameter] string $header): self
    {
        return Extension::answers('locale')
            ? self::fromNative(NativeAcceptLanguage::read($header))
            : self::own($header);
    }

    /** The header the extension read, which answers for it. */
    private static function fromNative(NativeAcceptLanguage $native): self
    {
        return new self(
            array_map(Range::fromNative(...), $native->ranges()),
            array_map(Range::fromNative(...), $native->refused()),
            $native,
        );
    }

    /** What {@see AcceptLanguage::read()} answers, by the package's own code. */
    private static function own(#[SensitiveParameter] string $header): self
    {
        $entries = [];
        foreach (\array_slice(explode(',', $header), 0, self::MOST_ENTRIES) as $text) {
            $entry = self::entry($text);
            if ($entry !== null) {
                $entries[] = $entry;
            }
        }
        $entries = Lists::sorted($entries, static fn(
            #[SensitiveParameter]
            array $one,
            #[SensitiveParameter]
            array $other,
        ): int => $other[1] <=> $one[1]);
        $ranges = [];
        $refused = [];
        foreach ($entries as [$range, $weight]) {
            if ($weight > 0) {
                $ranges[] = $range;
            } elseif ((string) $range !== '*') {
                $refused[] = $range;
            }
        }

        return new self($ranges, $refused);
    }

    /**
     * The ranges that are asked for, the most wanted first. Ranges that are wanted as much are
     * in the order of the header.
     *
     * @return list<Range>
     */
    public function ranges(): array
    {
        return $this->ranges;
    }

    /**
     * The ranges that are not acceptable, which have a weight of zero. `*` is not among them: a
     * language nobody asked for is never chosen.
     *
     * @return list<Range>
     */
    public function refused(): array
    {
        return $this->refused;
    }

    /**
     * The one available tag that is best, as {@see Languages::lookup()} chooses it, among those
     * that are not refused.
     *
     * @param list<Tag> $available
     */
    public function lookup(#[SensitiveParameter] array $available): ?Tag
    {
        if ($this->native === null) {
            return Languages::lookup(
                $this->ranges,
                Lists::filter($available, fn(Tag $tag): bool => !$this->refuses($tag)),
            );
        }
        $chosen = $this->native->lookup(Languages::tags($available));

        return $chosen === null ? null : Languages::handed($chosen, $available);
    }

    /**
     * Whether the longest range that matches `tag` is one that is refused, because that is the one that is about it
     * most.
     */
    private function refuses(Tag $tag): bool
    {
        $refused = self::lengths($this->refused, $tag);
        $wanted = self::lengths($this->ranges, $tag);

        return $refused !== [] && ($wanted === [] || max($refused) > max($wanted));
    }

    /**
     * @param list<Range> $ranges
     *
     * @return array<int> how long each of the ranges that match `tag` is
     */
    private static function lengths(#[SensitiveParameter] array $ranges, Tag $tag): array
    {
        $matching = Lists::filter($ranges, static fn(Range $range): bool => $range->matches($tag));

        return array_map(static fn(Range $range): int => \strlen((string) $range), $matching);
    }

    /** @return array{Range, int}|null a range and its weight, in thousandths */
    private static function entry(#[SensitiveParameter] string $text): ?array
    {
        $cut = strpos($text, ';');
        $weight = $cut === false ? 1000 : self::weight(trim(substr($text, $cut + 1), " \t"));
        if ($weight === null) {
            return null;
        }
        try {
            return [Range::parse(trim($cut === false ? $text : substr($text, 0, $cut), " \t")), $weight];
        } catch (TagError) {
            return null;
        }
    }

    /** The weight in `q=0.8`: from 0 to 1, with no more than three decimals. */
    private static function weight(#[SensitiveParameter] string $parameter): ?int
    {
        if (preg_match('/^[qQ]=([01])(?:\.([0-9]{0,3}))?$/D', $parameter, $read) !== 1) {
            return null;
        }
        $thousandths = (int) str_pad($read[2] ?? '', 3, '0');

        return match (true) {
            $read[1] === '0' => $thousandths,
            $thousandths === 0 => 1000,
            default => null,
        };
    }
}
