<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Tests;

use Closure;
use Lunarlight\Locale\AcceptLanguage;
use Lunarlight\Locale\Languages;
use Lunarlight\Locale\Range;
use Lunarlight\Locale\Spelling;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;

/** What an input holds is in `vectors/locale/README.md`. */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'locale';

    protected function answer(Input $input): array
    {
        foreach (['read', 'write'] as $asked) {
            if ($input->has($asked)) {
                $spelling = Spelling::from($input->text('spelling'));

                return ['ok' => self::each($input->texts($asked), self::spelled($asked, $spelling))];
            }
        }
        $available = array_map(Tag::parse(...), $input->texts('available'));
        foreach (['parse', 'canonical', 'validate', 'fallbacks', 'filter', 'lookup', 'accept'] as $asked) {
            if ($input->has($asked)) {
                return ['ok' => self::each($input->texts($asked), self::asked($asked, $available))];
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
                Languages::filter(self::ranges($text), $available),
            ),
            'lookup' => static fn(string $text): ?string => self::text(
                Languages::lookup(self::ranges($text), $available),
            ),
            default => static function (string $text) use ($available): array {
                $accept = AcceptLanguage::read($text);

                return [
                    'ranges' => array_map(strval(...), $accept->ranges()),
                    'refused' => array_map(strval(...), $accept->refused()),
                    'lookup' => self::text($accept->lookup($available)),
                ];
            },
        };
    }

    /** @return Closure(string): mixed the tag a text spells and how it is written back, or the spelling of a tag */
    private static function spelled(string $asked, Spelling $spelling): Closure
    {
        if ($asked === 'read') {
            return static function (string $text) use ($spelling): array {
                $tag = $spelling->read($text);

                return ['tag' => (string) $tag, 'written' => $spelling->write($tag)];
            };
        }

        return static function (string $text) use ($spelling): string {
            $tag = Tag::parse($text);
            $written = $spelling->write($tag);
            self::assertEquals($tag, $spelling->read($written), $written);

            return $written;
        };
    }

    /** @return array<string, mixed> */
    private static function parse(string $text): array
    {
        $tag = Tag::parse($text);
        self::assertEquals($tag, Tag::parse((string) $tag));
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

        return array_filter($parts, static fn(mixed $part): bool => $part !== null);
    }

    /**
     * What `answer` gives for each of the texts, under the text.
     *
     * @param list<string> $texts
     * @param Closure(string): mixed $answer
     *
     * @return array<string, mixed>
     */
    private static function each(array $texts, Closure $answer): array
    {
        $answers = [];
        foreach ($texts as $text) {
            try {
                $answers[$text] = $answer($text);
            } catch (TagError $error) {
                $answers[$text] = ['error' => $error->fault->value];
            }
        }

        return $answers;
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
