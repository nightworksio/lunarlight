<?php

declare(strict_types=1);

namespace Lunarlight\Locale;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Locale\Internal\Subtags;
use Lunarlight\Native\Locale\Spelling as NativeSpelling;
use SensitiveParameter;

/**
 * A system that writes a language its own way: `pt_BR` for the language tag `pt-BR` in a POSIX
 * locale, and `pt-rBR` in an Android resource.
 *
 * {@see Spelling::read()} takes a text in the system's spelling and gives the tag it means, and
 * {@see Spelling::write()} gives the text back. Writing a tag and reading the text gives the same
 * tag. Reading a text and writing its tag gives the same text, up to case, which means nothing in
 * a tag either, except where a system has a second form of one language: each says which, and
 * reads it, and writes the first.
 *
 * A tag holds parts a system has no place for, and a system has parts no tag holds. Either is
 * refused with {@see Fault::Unspellable}, rather than left out or read as something near it: a
 * translation found under a name that means another language is worse than none.
 *
 * Where ext-lunarlight of this version is loaded, the extension reads and writes the spelling.
 */
enum Spelling: string
{
    /**
     * A POSIX locale name, as `LANG`, `setlocale` and gettext's catalogs have it:
     * `language[_territory][.codeset][@modifier]`, such as `pt_BR` and `sr_RS@latin`.
     *
     * The language has two or three letters, and the territory is a region. The modifier is a
     * script where it names one (`latin` is `Latn`, `cyrillic` is `Cyrl`, `devanagari` is `Deva`,
     * `arabic` is `Arab`) and otherwise a variant, as in `ca_ES@valencia`. A modifier that is
     * neither, such as the currency of `de_DE@euro`, is refused, and so are `C` and `POSIX`, which
     * name no language. A tag with a script the list does not name, with both a script and a
     * variant, or with more than one variant, has no POSIX name: {@see Spelling::Underscored}
     * spells every tag.
     *
     * A codeset names how the text is encoded, which is no part of a language. UTF-8 is read,
     * however it is written (`UTF-8`, `utf8`), and never written: it is what every text here is
     * already, so nothing is lost. Any other codeset is refused, because it says the caller's
     * bytes are not UTF-8, and a bare language would hide that.
     */
    case Posix = 'posix';

    /**
     * An Android resource qualifier for a language: `pt` and `pt-rBR`, or the BCP 47 form with
     * `+` between its subtags, `b+sr+Latn` and `b+es+419`. It is the qualifier alone, without
     * `values-` or the qualifiers around it.
     *
     * Android holds a language of two or three letters, a script, a region and one variant. A tag
     * is written in the first form when it can be, because older devices read only that one, and
     * the BCP 47 form of such a tag, `b+pt+BR`, is read as well. The language `car` is always
     * written in the second form, because Android reads `car` alone as the car dock.
     */
    case Android = 'android';

    /**
     * The tag with `_` between its subtags, such as `zh_Hant_TW`, as many translation frameworks
     * name their files. It spells every tag.
     */
    case Underscored = 'underscored';

    /** The scripts a POSIX locale names in its `@modifier`, as in `sr@latin`, by their subtags. */
    private const array SCRIPTS = [
        'Latn' => 'latin',
        'Cyrl' => 'cyrillic',
        'Deva' => 'devanagari',
        'Arab' => 'arabic',
    ];

    /**
     * The language `text` spells in this system. The language need not exist:
     * {@see Tag::validate()} asks the registry.
     *
     * @throws TagError of {@see Fault::TooLong} for a text longer than {@see Tag::MOST_BYTES},
     *                  whatever it holds, of {@see Fault::NotUtf8} for one that is not UTF-8, of
     *                  {@see Fault::Malformed} for one that is not spelled as this system spells a
     *                  language, and of {@see Fault::Unspellable} for one with a part no tag holds,
     *                  or that means a tag this system cannot write back
     */
    public function read(#[SensitiveParameter] string $text): Tag
    {
        if (Extension::answers('locale')) {
            return Tag::fromNative(NativeSpelling::read($this->value, $text));
        }
        if (\strlen($text) > Tag::MOST_BYTES) {
            throw new TagError(Fault::TooLong);
        }
        if (!Utf8::is($text)) {
            throw new TagError(Fault::NotUtf8);
        }
        $tag = Tag::read(match ($this) {
            self::Posix => self::posix($text),
            self::Android => self::android($text),
            self::Underscored => self::hyphenated($text, '_'),
        });
        // A text that reads as a tag this system cannot write would not come back: `zh@hakka`
        // reads as the grandfathered `zh-hakka`, whose parts mean nothing apart.
        $this->write($tag);

        return $tag;
    }

    /**
     * `tag` as this system spells it.
     *
     * @throws TagError of {@see Fault::Unspellable}, with the first part of the tag this system has
     *                  no place for
     */
    public function write(Tag $tag): string
    {
        $native = $tag->native();

        return $native === null ? $this->own($tag) : NativeSpelling::write($this->value, $native);
    }

    /** What {@see Spelling::write()} answers, by the package's own code. */
    private function own(Tag $tag): string
    {
        return match ($this) {
            self::Posix => self::writePosix($tag),
            self::Android => self::writeAndroid($tag),
            self::Underscored => str_replace('-', '_', (string) $tag),
        };
    }

    /** The tag a POSIX locale name spells, with hyphens. */
    private static function posix(#[SensitiveParameter] string $text): string
    {
        [$text, $modifier] = self::split($text, '@');
        [$name, $codeset] = self::split($text, '.');
        if ($name === 'C' || $name === 'POSIX') {
            throw new TagError(Fault::Unspellable, $name);
        }
        [$language, $territory] = self::split($name, '_');
        if (!self::short($language)) {
            throw new TagError(Fault::Malformed, $language);
        }
        if ($territory !== null && !Subtags::region($territory)) {
            throw new TagError(Fault::Malformed, $territory);
        }
        if ($codeset === '') {
            throw new TagError(Fault::Malformed, '');
        }
        if ($codeset !== null && !self::utf8($codeset)) {
            throw new TagError(Fault::Unspellable, $codeset);
        }
        $subtags = [$language];
        $variant = null;
        // gettext's modifier names a script, which follows the language, or a variant, which
        // follows the rest.
        if ($modifier !== null) {
            $script = null;
            foreach (self::SCRIPTS as $code => $named) {
                if (strcasecmp($named, $modifier) === 0) {
                    $script = $code;
                    break;
                }
            }
            if ($script !== null) {
                $subtags[] = $script;
            } elseif (Subtags::variant($modifier)) {
                $variant = $modifier;
            } else {
                $unheld = $modifier !== '' && Subtags::alphanumeric($modifier);

                throw new TagError($unheld ? Fault::Unspellable : Fault::Malformed, $modifier);
            }
        }

        $subtags[] = $territory;
        $subtags[] = $variant;

        return implode('-', Lists::filter($subtags, static fn(
            #[SensitiveParameter]
            ?string $subtag,
        ): bool => $subtag !== null));
    }

    /**
     * Whether `codeset` names UTF-8, in any of the ways locales write it. As the C library does,
     * only its letters and digits are compared, in lower case.
     */
    private static function utf8(#[SensitiveParameter] string $codeset): bool
    {
        return strtolower((string) preg_replace('/[^A-Za-z0-9]/', '', $codeset)) === 'utf8';
    }

    private static function writePosix(Tag $tag): string
    {
        [$language, $variant] = self::plain($tag);
        $script = $tag->script();
        if ($script !== null && $variant !== null) {
            throw new TagError(Fault::Unspellable, $variant);
        }
        $modifier = $script === null
            ? $variant
            : self::SCRIPTS[$script] ?? throw new TagError(Fault::Unspellable, $script);
        // `sr@latin` is read as a script, so a variant of that name would not come back.
        if ($variant !== null && \in_array($variant, self::SCRIPTS, true)) {
            throw new TagError(Fault::Unspellable, $variant);
        }
        $region = $tag->region();

        return $language . ($region === null ? '' : "_{$region}") . ($modifier === null ? '' : "@{$modifier}");
    }

    /** The tag an Android qualifier spells, with hyphens. */
    private static function android(#[SensitiveParameter] string $text): string
    {
        if (str_starts_with($text, 'b+') || str_starts_with($text, 'B+')) {
            return self::hyphenated(substr($text, 2), '+');
        }
        [$language, $qualifier] = self::split($text, '-');
        if (!self::short($language) || strcasecmp($language, 'car') === 0) {
            throw new TagError(Fault::Malformed, $language);
        }
        if ($qualifier === null) {
            return $language;
        }
        // Android's `r` tells a region from a language. Android reads every qualifier in lower
        // case, so `R` is the same letter.
        if (preg_match('/^[rR]([A-Za-z]{2})$/D', $qualifier, $region) !== 1) {
            throw new TagError(Fault::Malformed, $qualifier);
        }

        return "{$language}-{$region[1]}";
    }

    private static function writeAndroid(Tag $tag): string
    {
        [$language, $variant] = self::plain($tag);
        $region = $tag->region();
        // Android reads `car` alone as the car dock, and its first form holds a language and a
        // region of two letters and nothing more.
        if ($language !== 'car' && $tag->script() === null && $variant === null) {
            if ($region === null) {
                return $language;
            }
            if (\strlen($region) === 2) {
                return "{$language}-r{$region}";
            }
        }

        return 'b+' . str_replace('-', '+', (string) $tag);
    }

    /**
     * The language of a tag that has no more than a language of two or three letters, a script,
     * a region and one variant, and its variant: what POSIX and Android have places for.
     *
     * @return array{string, ?string}
     */
    private static function plain(Tag $tag): array
    {
        $language = $tag->language() ?? throw new TagError(Fault::Unspellable, (string) $tag);
        if (\strlen($language) > 3) {
            throw new TagError(Fault::Unspellable, $language);
        }
        $variants = $tag->variants();
        $unheld = $tag->extlang() ?? $variants[1] ?? $tag->extensions() ?? $tag->privateUse();
        if ($unheld !== null) {
            throw new TagError(Fault::Unspellable, $unheld);
        }

        return [$language, $variants[0] ?? null];
    }

    /**
     * Whether `subtag` is a language of two or three letters, as ISO 639 has them and POSIX and
     * Android read them.
     */
    private static function short(#[SensitiveParameter] string $subtag): bool
    {
        return preg_match('/^[A-Za-z]{2,3}\z/', $subtag) === 1;
    }

    /**
     * `text` with hyphens for the `separator` between its subtags. A hyphen in it is refused,
     * because this system separates something else with it.
     *
     * @param non-empty-string $separator
     */
    private static function hyphenated(#[SensitiveParameter] string $text, string $separator): string
    {
        $hyphened = static fn(#[SensitiveParameter] string $subtag): bool => str_contains($subtag, '-');
        $subtag = Lists::find(explode($separator, $text), $hyphened);
        if ($subtag !== null) {
            throw new TagError(Fault::Malformed, $subtag);
        }

        return str_replace($separator, '-', $text);
    }

    /**
     * `text` before the first `separator`, and what follows it, or null where there is none.
     *
     * @param non-empty-string $separator
     *
     * @return array{string, ?string}
     */
    private static function split(#[SensitiveParameter] string $text, string $separator): array
    {
        $parts = explode($separator, $text, 2);

        return [$parts[0], $parts[1] ?? null];
    }
}
