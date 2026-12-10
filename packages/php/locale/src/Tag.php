<?php

declare(strict_types=1);

namespace Lunarlight\Locale;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Locale\Internal\Cldr;
use Lunarlight\Locale\Internal\Likely;
use Lunarlight\Locale\Internal\Names;
use Lunarlight\Locale\Internal\Registry;
use Lunarlight\Locale\Internal\Subtags;
use Lunarlight\Native\Locale\Tag as NativeTag;
use SensitiveParameter;
use Stringable;

/**
 * A well-formed language tag (RFC 5646), such as `nl-BE` or `zh-Hant-TW`.
 *
 * It is written in the case the RFC recommends, whatever case it was read in, so two tags that
 * differ in case alone are the same text. Its subtags need not exist: {@see Tag::validate()}
 * asks the registry.
 *
 * Where ext-lunarlight of this version is loaded, a tag is the extension's, which answers each
 * question, and the code here reads no tag at all.
 */
final readonly class Tag implements Stringable
{
    /** The longest tag that is read, in bytes. The RFC sets no limit, and a tag often comes from a stranger. */
    public const int MOST_BYTES = 128;

    /**
     * Where the parts of a tag start that is all rest: a grandfathered one, read whole, and the
     * extension's, which is never read here.
     */
    private const array ALL_REST = [0, 0, 0, 0, 0, 0];

    /**
     * @param array{int, int, int, int, int, int} $starts where the extended language, the
     *                                                    script, the region, the variants, the
     *                                                    extensions and the rest start: one past
     *                                                    the hyphen that ends the part before. A
     *                                                    tag without a language is all rest.
     *                                                    Unread, for the extension's tag.
     */
    private function __construct(
        #[SensitiveParameter]
        private string $text,
        #[SensitiveParameter]
        private array $starts,
        private ?NativeTag $native = null,
    ) {}

    /**
     * The tag `text` writes. The length is checked first, so more than {@see Tag::MOST_BYTES}
     * bytes are {@see Fault::TooLong} whatever they hold, and then that they are UTF-8.
     *
     * @throws TagError where `text` is not a language tag
     */
    public static function parse(#[SensitiveParameter] string $text): self
    {
        return Extension::answers('locale') ? self::fromNative(NativeTag::parse($text)) : self::read($text);
    }

    /**
     * @internal The tag the extension read, which answers for it.
     */
    public static function fromNative(NativeTag $tag): self
    {
        return new self((string) $tag, self::ALL_REST, $tag);
    }

    /**
     * @internal The tag the extension answers for, where it does.
     */
    public function native(): ?NativeTag
    {
        return $this->native;
    }

    /**
     * @internal `text` as this package reads it, without the extension.
     *
     * @throws TagError where `text` is not a language tag
     */
    public static function read(#[SensitiveParameter] string $text): self
    {
        if (\strlen($text) > self::MOST_BYTES) {
            throw new TagError(Fault::TooLong);
        }
        if (!Utf8::is($text)) {
            throw new TagError(Fault::NotUtf8);
        }
        $starts = Registry::isGrandfathered(strtolower($text)) ? self::ALL_REST : Subtags::starts($text);

        return new self(Subtags::cased($text), $starts);
    }

    /** The tag, as it is written. */
    public function __toString(): string
    {
        return $this->text;
    }

    /**
     * The primary language: `nl` of `nl-BE`. A tag for private use (`x-ours`) has none, nor
     * does a grandfathered one (`i-klingon`), whose parts mean nothing apart.
     */
    public function language(): ?string
    {
        if ($this->native !== null) {
            return $this->native->language();
        }

        return $this->part(0, $this->starts[0]);
    }

    /** The extended language: `yue` of `zh-yue`. */
    public function extlang(): ?string
    {
        if ($this->native !== null) {
            return $this->native->extlang();
        }

        return $this->part($this->starts[0], $this->starts[1]);
    }

    /** The script: `Hant` of `zh-Hant-TW`. */
    public function script(): ?string
    {
        if ($this->native !== null) {
            return $this->native->script();
        }

        return $this->part($this->starts[1], $this->starts[2]);
    }

    /** The region: `BE` of `nl-BE`, `419` of `es-419`. */
    public function region(): ?string
    {
        if ($this->native !== null) {
            return $this->native->region();
        }

        return $this->part($this->starts[2], $this->starts[3]);
    }

    /** @return list<string> the variants: `1996` of `de-1996` */
    public function variants(): array
    {
        if ($this->native !== null) {
            return $this->native->variants();
        }

        $variants = $this->part($this->starts[3], $this->starts[4]);

        return $variants === null ? [] : explode('-', $variants);
    }

    /** The extensions, as they are written: `u-ca-buddhist` of `th-u-ca-buddhist`. */
    public function extensions(): ?string
    {
        if ($this->native !== null) {
            return $this->native->extensions();
        }

        return $this->part($this->starts[4], $this->starts[5]);
    }

    /** What is for private use, with its `x`: `x-ours` of `en-x-ours`. */
    public function privateUse(): ?string
    {
        if ($this->native !== null) {
            return $this->native->privateUse();
        }

        $rest = $this->rest();

        return $rest !== null && str_starts_with($rest, 'x') ? $rest : null;
    }

    /**
     * The one form of the tags that mean the same (RFC 5646, 4.5): each deprecated subtag
     * replaced by its successor, an extended language alone, and the extensions in order.
     *
     * `iw` is `he`, `zh-yue` is `yue`, and `en-BU` is `en-MM`. Making a canonical tag canonical
     * changes nothing. A tag stays as it is where its canonical form would be longer than
     * {@see Tag::MOST_BYTES}.
     */
    public function canonical(): self
    {
        if ($this->native !== null) {
            return self::fromNative($this->native->canonical());
        }

        $text = $this->replaced();
        try {
            return self::read(Registry::replacement('tag', $text) ?? $text);
        } catch (TagError) {
            return $this;
        }
    }

    /**
     * Asks the IANA registry whether each subtag exists, as RFC 5646 (2.2.9) calls a tag valid.
     * A deprecated subtag exists. What an extension holds is its own, and what is for private
     * use is nobody else's, so neither is looked at.
     *
     * @throws TagError of {@see Fault::Unregistered}, with the first subtag that does not exist
     */
    public function validate(): void
    {
        if ($this->native !== null) {
            $this->native->validate();
        } else {
            $this->registered();
        }
    }

    /**
     * What {@see Tag::validate()} asks, by the package's own code.
     *
     * @throws TagError of {@see Fault::Unregistered}, with the first subtag that does not exist
     */
    private function registered(): void
    {
        $subtags = [['language', $this->language()], ['script', $this->script()], ['region', $this->region()]];
        foreach ($this->variants() as $variant) {
            $subtags[] = ['variant', $variant];
        }
        foreach ($subtags as [$kind, $subtag]) {
            if ($subtag !== null && !Registry::isRegistered($kind, strtolower($subtag))) {
                throw new TagError(Fault::Unregistered, $subtag);
            }
        }
        $extlang = $this->extlang();
        $language = $this->language();
        if ($extlang !== null && ($language === null || !Registry::extends($language, $extlang))) {
            throw new TagError(Fault::Unregistered, $extlang);
        }
    }

    /**
     * The tag with the script and region it leaves out, and its language if it is `und`, as
     * CLDR finds them likely: `en` is `en-Latn-US`, `zh-TW` is `zh-Hant-TW`, and `und-Cyrl` is
     * `ru-Cyrl-RU`.
     *
     * This is Add Likely Subtags of UTS #35. The tag is first made canonical as CLDR's aliases
     * say, which is more than {@see Tag::canonical()} does: `iw` is `he` and `sh` is `sr-Latn`,
     * and the script `Zzzz` and the region `ZZ`, which say nothing, are left out. A subtag the
     * tag has is never changed, so `en-Cyrl` is `en-Cyrl-US`. The variants are put in
     * alphabetical order, and what follows them is kept as it is written.
     *
     * @throws TagError of {@see Fault::NoLikelySubtags} for a language CLDR knows nothing of,
     *                  unless the tag has its script and region already, of
     *                  {@see Fault::Unregistered} for an extended language that is not one of
     *                  the tag's language, and of {@see Fault::TooLong} where the tag would be
     *                  longer than {@see Tag::MOST_BYTES}
     */
    public function maximize(): self
    {
        return $this->native === null ? Likely::maximize($this) : self::fromNative($this->native->maximize());
    }

    /**
     * The shortest tag that {@see Tag::maximize()} gives the same tag for: `en-Latn-US` is `en`,
     * `zh-Hant-TW` is `zh-TW`, and `zh-Hans-CN` is `zh`.
     *
     * This is Remove Likely Subtags of UTS #35, which keeps the region rather than the script
     * where either would do, as CLDR does by default: `zh-Hant` is `zh-TW`. The variants and
     * what follows them are kept as `maximize` keeps them.
     *
     * @throws TagError as {@see Tag::maximize()}
     */
    public function minimize(): self
    {
        return $this->native === null ? Likely::minimize($this) : self::fromNative($this->native->minimize());
    }

    /**
     * What CLDR calls the language in English: `Dutch` for `nl`, `Flemish` for `nl-BE`, and
     * `Traditional Chinese` for `zh-Hant-TW`.
     *
     * The tag is first made canonical, so `iw` is named as `he` is. Its name is CLDR's for the
     * first of its language with its script and region, with its region, with its script, and
     * alone, that CLDR names, as UTS #35 finds a locale's display name. A region CLDR does not
     * name the language with is left unsaid: no name of a region is carried. A tag without a
     * language, as `x-ours`, has no name.
     */
    public function englishName(): ?string
    {
        return $this->native === null ? Names::english($this) : $this->native->englishName();
    }

    /**
     * What CLDR calls the language in that language: `Nederlands` for `nl`, and `français` for
     * `fr`, in lower case as CLDR writes it. It is found as {@see Tag::englishName()} is, and a
     * language CLDR has no locale of, as `tl`, has none.
     */
    public function ownName(): ?string
    {
        return $this->native === null ? Names::own($this) : $this->native->ownName();
    }

    /**
     * The language `name` is the English or the own name of, as CLDR names it: `nl` for `Dutch`
     * and for `Nederlands`, `pt-BR` for `Brazilian Portuguese`.
     *
     * A name is matched without its case and its accents, so `NORSK BOKMAL` is `nb`, through the
     * folding table every implementation reads, and the name must be the whole of `name`: the
     * spaces around it are the caller's to take away. Bytes that are not UTF-8 name none.
     */
    public static function named(#[SensitiveParameter] string $name): ?self
    {
        if (Extension::answers('locale')) {
            $native = NativeTag::named($name);

            return $native === null ? null : self::fromNative($native);
        }
        $key = Names::named($name);

        return $key === null ? null : self::read($key);
    }

    /**
     * Which way the language is written: as its script is, which is the tag's own or the one
     * {@see Tag::maximize()} finds likely. `ar` and `pa-PK` are written from right to left, as are
     * `ar-Arab` and `und-IL`, and `pa`, `ar-Latn` and `en` from left to right.
     *
     * CLDR's script metadata says which scripts are written from right to left. A tag whose script
     * cannot be told, as `x-ours` and a language CLDR knows nothing of, is written from left to
     * right, since an answer is needed and that is what a page assumes without one.
     */
    public function direction(): Direction
    {
        return $this->native === null ? $this->ownDirection() : Direction::from($this->native->direction());
    }

    /** Which way the language is written, as this package reads it. */
    private function ownDirection(): Direction
    {
        try {
            $script = Likely::maximize($this)->script();
        } catch (TagError) {
            $script = null;
        }
        $script ??= $this->script();

        return $script !== null && Cldr::isRtl($script) ? Direction::Rtl : Direction::Ltr;
    }

    /**
     * @internal The tag read by the grammar alone, even where it is grandfathered: UTS #35
     *           reads `art-lojban` as a language and a variant. A grandfathered tag the grammar
     *           cannot read, such as `i-klingon`, is refused.
     *
     * @throws TagError where the grammar cannot read it
     */
    public function regular(): self
    {
        return new self($this->text, Subtags::starts($this->text));
    }

    /** @internal What is for private use, or the whole of a grandfathered tag. */
    public function rest(): ?string
    {
        $rest = substr($this->text, $this->starts[5]);

        return $rest === '' ? null : $rest;
    }

    private function part(int $start, int $next): ?string
    {
        return $next > $start ? substr($this->text, $start, $next - 1 - $start) : null;
    }

    /**
     * The tag in lower case, with each of its parts replaced. The whole is looked up after its
     * parts, because a replaced part may leave a tag that is deprecated as a whole.
     */
    private function replaced(): string
    {
        $language = self::lower($this->language());
        $extlang = self::lower($this->extlang());
        if ($language !== null && $extlang !== null && Registry::extends($language, $extlang)) {
            [$language, $extlang] = [$extlang, null];
        }
        // A variant is written in lower case already.
        $variants = [];
        foreach ($this->variants() as $variant) {
            $variant = self::current('variant', $variant);
            if (!\in_array($variant, $variants, true)) {
                $variants[] = $variant;
            }
        }
        $region = self::lower($this->region());
        $subtags = [
            $language === null ? null : self::current('language', $language),
            $extlang,
            self::lower($this->script()),
            $region === null ? null : self::current('region', $region),
            ...$variants,
            ...self::sorted($this->extensions()),
            self::lower($this->rest()),
        ];

        return implode('-', Lists::filter($subtags, static fn(
            #[SensitiveParameter]
            ?string $subtag,
        ): bool => $subtag !== null));
    }

    private static function lower(#[SensitiveParameter] ?string $part): ?string
    {
        return $part === null ? null : strtolower($part);
    }

    /** What `subtag` is called now. */
    private static function current(string $kind, #[SensitiveParameter] string $subtag): string
    {
        return Registry::replacement($kind, $subtag) ?? $subtag;
    }

    /** @return list<string> each extension with its contents, in the order of their letters */
    private static function sorted(#[SensitiveParameter] ?string $extensions): array
    {
        $sorted = [];
        foreach ($extensions === null ? [] : explode('-', $extensions) as $subtag) {
            if ($sorted !== [] && \strlen($subtag) > 1) {
                $sorted[array_key_last($sorted)] .= "-{$subtag}";
            } else {
                $sorted[] = $subtag;
            }
        }
        sort($sorted, SORT_STRING);

        return $sorted;
    }
}
