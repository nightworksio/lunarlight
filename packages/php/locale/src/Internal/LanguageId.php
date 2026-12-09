<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Locale\Fault;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use SensitiveParameter;

/**
 * A tag as UTS #35 takes it apart: its language, script, region and variants, and what follows
 * them.
 *
 * @internal
 */
final readonly class LanguageId
{
    /**
     * @param ?string $language the language, which is null for `und`
     * @param list<string> $variants in alphabetical order, each once
     * @param ?string $rest the extensions and what is for private use, as they are written
     */
    public function __construct(
        #[SensitiveParameter]
        public ?string $language,
        #[SensitiveParameter]
        public ?string $script,
        #[SensitiveParameter]
        public ?string $region,
        #[SensitiveParameter]
        public array $variants = [],
        #[SensitiveParameter]
        public ?string $rest = null,
    ) {}

    /**
     * The parts of `tag`, which the grammar reads. An extended language is the language itself
     * (RFC 5646, 4.5, step 3): `zh-yue` is `yue`.
     *
     * @throws TagError of {@see Fault::Unregistered} for an extended language that is not one of
     *                  the tag's language
     */
    public static function of(Tag $tag): self
    {
        $language = $tag->language() ?? 'und';
        $extlang = $tag->extlang();
        if ($extlang !== null) {
            if (!Registry::extends($language, $extlang)) {
                throw new TagError(Fault::Unregistered, $extlang);
            }
            $language = $extlang;
        }
        $variants = $tag->variants();
        sort($variants, SORT_STRING);
        $rest = implode('-', Lists::filter(
            [$tag->extensions(), $tag->privateUse()],
            static fn(#[SensitiveParameter] ?string $part): bool => $part !== null,
        ));

        return new self(
            $language === 'und' ? null : $language,
            $tag->script(),
            $tag->region(),
            $variants,
            $rest === '' ? null : $rest,
        );
    }

    /**
     * The tag these parts are, with `und` for no language.
     *
     * @throws TagError of {@see Fault::TooLong} where it is longer than {@see Tag::MOST_BYTES}
     */
    public function tag(): Tag
    {
        $subtags = [$this->language ?? 'und', $this->script, $this->region, ...$this->variants, $this->rest];

        return Tag::read(implode('-', Lists::filter($subtags, static fn(
            #[SensitiveParameter]
            ?string $subtag,
        ): bool => $subtag !== null)));
    }

    /**
     * These parts with others for the variants and what follows them.
     *
     * @param list<string> $variants
     */
    public function with(#[SensitiveParameter] array $variants, #[SensitiveParameter] ?string $rest): self
    {
        return new self($this->language, $this->script, $this->region, $variants, $rest);
    }

    /**
     * Each subtag a rule may match, in the order of a languageId.
     *
     * @return list<array{string, string}> the field of each, and the subtag
     */
    public function subtags(): array
    {
        $subtags = [];
        foreach ([
            'language' => $this->language,
            'script' => $this->script,
            'region' => $this->region,
        ] as $field => $subtag) {
            if ($subtag !== null) {
                $subtags[] = [$field, $subtag];
            }
        }
        foreach ($this->variants as $variant) {
            $subtags[] = ['variant', $variant];
        }

        return $subtags;
    }

    /** Whether two tags have the same language, script and region. */
    public function same(self $other): bool
    {
        return [$this->language, $this->script, $this->region] === [$other->language, $other->script, $other->region];
    }
}
