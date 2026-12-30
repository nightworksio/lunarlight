<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Locale\AcceptLanguage;
use Lunarlight\Locale\Languages;
use Lunarlight\Locale\Range;
use Lunarlight\Locale\Spelling;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;

/**
 * Every vector under `vectors/locale/`, answered by the extension's classes as the crate's own
 * runner answers it. A tag is compared with another by what it writes: the extension's objects
 * show nothing else. What an input holds is in `vectors/locale/README.md`.
 */
final class LocaleVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'locale';

    protected function answer(Input $input): array
    {
        // Where the texts are base64, each stands for the bytes that are asked of, and the answer
        // is under the base64: a PHP string is bytes, so the reader of a text is the reader of
        // bytes.
        $bytes = $input->any('base64') === true;
        foreach (['read', 'write'] as $asked) {
            if ($input->has($asked)) {
                $spelling = $input->text('spelling');

                return ['ok' => self::each($input->texts($asked), self::spelled($asked, $spelling), $bytes)];
            }
        }
        if ($input->has('spelled')) {
            return ['ok' => self::each($input->texts('spelled'), self::told(...), $bytes)];
        }
        if ($input->has('likely')) {
            return ['ok' => self::each($input->texts('likely'), self::likely(...))];
        }
        if ($input->has('address_words')) {
            $words = static fn(string $text): array => Tag::parse($text)->addressing();

            return ['ok' => self::each($input->texts('address_words'), $words)];
        }
        if ($input->has('address_marks')) {
            $language = Tag::parse($input->text('language'));

            return ['ok' => self::each($input->texts('address_marks'), $language->addressMarks(...))];
        }
        foreach (['names', 'named', 'direction', 'iso_639_1'] as $asked) {
            if ($input->has($asked)) {
                return ['ok' => self::each($input->texts($asked), self::language($asked))];
            }
        }
        $available = array_map(Tag::parse(...), $input->texts('available'));
        foreach (['parse', 'canonical', 'validate', 'fallbacks', 'filter', 'lookup', 'accept', 'shortened'] as $asked) {
            if ($input->has($asked)) {
                return ['ok' => self::each($input->texts($asked), self::asked($asked, $available), $bytes)];
            }
        }
        self::fail('it asks for nothing this runner knows');
    }

    /**
     * @param list<Tag> $available
     *
     * @return Closure(string): mixed
     */
    private static function asked(string $asked, array $available): Closure
    {
        return match ($asked) {
            'parse' => self::parse(...),
            'canonical' => static function (string $text): string {
                $canonical = Tag::parse($text)->canonical();
                self::assertSame((string) $canonical, (string) $canonical->canonical());

                return (string) $canonical;
            },
            'validate' => static function (string $text): bool {
                Tag::parse($text)->validate();

                return true;
            },
            'fallbacks' => static fn(string $text): array => array_map(
                strval(...),
                Languages::fallbacks(array_map(Tag::parse(...), explode(', ', $text))),
            ),
            'filter' => static fn(string $text): array => array_map(
                strval(...),
                self::handed(Languages::filter(self::ranges($text), $available), $available),
            ),
            'shortened' => Languages::shortened(...),
            'lookup' => static fn(string $text): ?string => self::text(
                self::handed([Languages::lookup(self::ranges($text), $available)], $available)[0],
            ),
            default => static function (string $text) use ($available): array {
                $accept = AcceptLanguage::read($text);

                return [
                    'ranges' => array_map(strval(...), $accept->ranges()),
                    'refused' => array_map(strval(...), $accept->refused()),
                    'lookup' => self::text(self::handed([$accept->lookup($available)], $available)[0]),
                ];
            },
        };
    }

    /**
     * What a choice among tags answered, each of which is one of the very tags it was handed.
     *
     * @template T of ?Tag
     *
     * @param list<T> $chosen
     * @param list<Tag> $available
     *
     * @return list<T>
     */
    private static function handed(array $chosen, array $available): array
    {
        foreach ($chosen as $tag) {
            if ($tag !== null) {
                self::assertContains($tag, $available, 'a tag it was handed');
            }
        }

        return $chosen;
    }

    /**
     * @return Closure(string): mixed what is asked of a language: its names, the one a name is of,
     *                                its direction or whether a code is ISO 639-1's
     */
    private static function language(string $asked): Closure
    {
        return match ($asked) {
            'names' => static function (string $text): array {
                $tag = Tag::parse($text);

                return ['english' => $tag->englishName(), 'own' => $tag->ownName()];
            },
            'named' => static fn(string $text): ?string => self::text(Tag::named($text)),
            'direction' => static fn(string $text): string => Tag::parse($text)->direction()->value,
            default => Languages::isIso6391(...),
        };
    }

    /** @return Closure(string): mixed the tag a text spells and how it is written back, or the spelling of a tag */
    private static function spelled(string $asked, string $name): Closure
    {
        $spelling = Spelling::from($name);
        if ($asked === 'read') {
            return static function (string $text) use ($spelling): array {
                $tag = $spelling->read($text);

                return ['tag' => (string) $tag, 'written' => $spelling->write($tag)];
            };
        }

        return static function (string $text) use ($spelling): string {
            $tag = Tag::parse($text);
            $written = $spelling->write($tag);
            self::assertSame((string) $tag, (string) $spelling->read($written), $written);

            return $written;
        };
    }

    /**
     * The tag with what CLDR finds likely added, and taken away. Each comes back from the other.
     *
     * @return array{maximize: mixed, minimize: mixed}
     */
    private static function likely(string $text): array
    {
        $tag = Tag::parse($text);
        $max = self::either($tag->maximize(...));
        $min = self::either($tag->minimize(...));
        if ($max instanceof Tag && $min instanceof Tag) {
            self::assertSame((string) $max, (string) $min->maximize(), $text);
            self::assertSame((string) $min, (string) $max->minimize(), $text);
        }
        $answer = static fn(Tag|TagError $one): mixed => $one instanceof Tag ? (string) $one : [
            'error' => $one->reason->value,
        ];

        return ['maximize' => $answer($max), 'minimize' => $answer($min)];
    }

    /**
     * The tag `answer` gives, or the error it is refused with.
     *
     * @param Closure(): Tag $answer
     */
    private static function either(Closure $answer): Tag|TagError
    {
        try {
            return $answer();
        } catch (TagError $error) {
            return $error;
        }
    }

    /** @return array<string, mixed> */
    private static function parse(string $text): array
    {
        $tag = Tag::parse($text);
        $variants = $tag->variants();
        $parts = [
            'tag' => (string) $tag,
            'language' => $tag->language(),
            'extlang' => $tag->extlang(),
            'script' => $tag->script(),
            'region' => $tag->region(),
            'variants' => $variants === [] ? null : $variants,
            'extensions' => $tag->extensions(),
            'private_use' => $tag->privateUse(),
        ];
        $again = Tag::parse((string) $tag);
        self::assertSame($parts['tag'], (string) $again);
        self::assertSame(
            [$tag->language(), $tag->extlang(), $tag->script(), $tag->region(), $variants],
            [$again->language(), $again->extlang(), $again->script(), $again->region(), $again->variants()],
        );
        self::assertSame([$tag->extensions(), $tag->privateUse()], [$again->extensions(), $again->privateUse()]);

        return array_filter($parts, static fn(mixed $part): bool => $part !== null);
    }

    /**
     * The tag a text spells in whichever system wrote it, that system, and the tag written back in
     * it.
     *
     * @return array{tag: string, spelling: string, written: string}
     */
    private static function told(string $text): array
    {
        [$tag, $spelling] = Spelling::readAny($text);
        self::assertSame((string) $tag, (string) $spelling->read($text), $text);

        return ['tag' => (string) $tag, 'spelling' => $spelling->value, 'written' => $spelling->write($tag)];
    }

    /**
     * What `answer` gives for each of the texts, under the text.
     *
     * @param list<string> $texts
     * @param Closure(string): mixed $answer
     * @param bool $bytes whether each text is the base64 of what is asked
     *
     * @return array<string, mixed>
     */
    private static function each(array $texts, Closure $answer, bool $bytes = false): array
    {
        $answers = [];
        foreach ($texts as $text) {
            try {
                $answers[$text] = $answer($bytes ? self::bytes($text) : $text);
            } catch (TagError $error) {
                $answers[$text] = ['error' => $error->reason->value];
            }
        }

        return $answers;
    }

    /** The bytes a base64 text of a vector stands for. */
    private static function bytes(string $text): string
    {
        $bytes = base64_decode($text, true);
        self::assertIsString($bytes, 'it is base64');

        return $bytes;
    }

    /** @return list<Range> */
    private static function ranges(string $text): array
    {
        return array_map(Range::parse(...), explode(', ', $text));
    }

    private static function text(?Tag $tag): ?string
    {
        return $tag === null ? null : (string) $tag;
    }
}
