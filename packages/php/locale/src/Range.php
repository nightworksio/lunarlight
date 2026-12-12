<?php

declare(strict_types=1);

namespace Lunarlight\Locale;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Locale\Internal\Subtags;
use SensitiveParameter;
use Stringable;

/**
 * What someone asks for: a language tag, or a pattern of one, such as `*-CH` for anything Swiss.
 *
 * It need not be a well-formed tag. A `*` after the first subtag changes nothing a range
 * matches, so it is left out: `de-*-DE` is `de-DE`.
 */
final readonly class Range implements Stringable
{
    private function __construct(
        #[SensitiveParameter]
        private string $text,
    ) {}

    /** @throws TagError where `text` is no range */
    public static function parse(#[SensitiveParameter] string $text): self
    {
        if (\strlen($text) > Tag::MOST_BYTES) {
            throw new TagError(Fault::TooLong);
        }
        if (!Utf8::is($text)) {
            throw new TagError(Fault::NotUtf8);
        }
        $kept = [];
        foreach (explode('-', $text) as $at => $subtag) {
            $known = $at === 0 ? Subtags::letters($subtag) : \strlen($subtag) <= 8 && Subtags::alphanumeric($subtag);
            if ($subtag !== '*' && ($subtag === '' || !$known)) {
                throw new TagError(Fault::Malformed, $subtag);
            }
            if ($at === 0 || $subtag !== '*') {
                $kept[] = $subtag;
            }
        }

        return new self(Subtags::cased(implode('-', $kept)));
    }

    /** The range that asks for `tag` and what is more specific than it. */
    public static function of(Tag $tag): self
    {
        return new self((string) $tag);
    }

    /** The range, as it is written. */
    public function __toString(): string
    {
        return $this->text;
    }

    /**
     * Whether the range matches a tag, by extended filtering (RFC 4647, 3.3.2): `de-DE` matches
     * `de-Latn-DE` and `de-DE-1996`, and not `de`.
     */
    public function matches(Tag $tag): bool
    {
        $subtags = explode('-', (string) $tag);
        $wanted = explode('-', $this->text);
        $language = array_shift($wanted);
        $first = array_shift($subtags);
        if ($language !== '*' && $language !== $first) {
            return false;
        }
        foreach ($wanted as $one) {
            do {
                $subtag = array_shift($subtags);
            } while ($subtag !== null && strcasecmp($one, $subtag) !== 0 && !Subtags::singleton($subtag));
            if ($subtag === null || strcasecmp($one, $subtag) !== 0) {
                return false;
            }
        }

        return true;
    }

    /** @internal The canonical form, where the range is a tag. */
    public function canonical(): string
    {
        try {
            return (string) Tag::read($this->text)->canonical();
        } catch (TagError) {
            return $this->text;
        }
    }
}
