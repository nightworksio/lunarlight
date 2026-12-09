<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Tests;

use Lunarlight\Locale\Fault;
use Lunarlight\Locale\Internal\Cldr;
use Lunarlight\Locale\Internal\Data;
use Lunarlight\Locale\Internal\Likely;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/** What the vectors do not ask of likely subtags: how the data is read, and the edges of the rules. */
final class LikelyTest extends TestCase
{
    /** @return iterable<array{string, string}> */
    public static function tables(): iterable
    {
        yield ['likely', 'tags'];
        yield ['aliases', 'legacy'];
        yield ['aliases', 'rules'];
    }

    public function testADataFileThatCannotBeReadIsAnErrorAndNotAnEmptyFile(): void
    {
        self::assertStringStartsWith("cldr ", Data::text('likely'));
        $this->expectExceptionObject(new RuntimeException('data/absent.txt cannot be read'));
        Cldr::line('absent', 'tags');
    }

    public function testBothFilesAreOfOneVersionOfCldr(): void
    {
        self::assertSame('49', Cldr::line('likely', 'cldr'));
        self::assertSame('49', Cldr::line('aliases', 'cldr'));
        self::assertSame('', Cldr::line('likely', 'nothing'));
        self::assertSame('', Cldr::line('likely', 'language'), 'a kind is a whole word');
    }

    #[DataProvider('tables')]
    public function testEveryKeyIsFoundAndNothingBetweenThem(string $name, string $kind): void
    {
        $words = Cldr::line($name, $kind);
        $values = [];
        foreach (explode(' ', $words) as $word) {
            [$key, $value] = explode('=', $word, 2);
            $values[$key] = $value;
        }
        foreach ($values as $key => $value) {
            self::assertSame($value, Cldr::find($words, $key), $key);
            self::assertNull(Cldr::find($words, "{$key}0"), $key);
            $tail = substr($key, 1);
            self::assertSame($values[$tail] ?? null, Cldr::find($words, $tail), "{$key}, without its first letter");
        }
        self::assertGreaterThan(20, \count($values));
        self::assertNull(Cldr::find($words, ''));
        self::assertNull(Cldr::find($words, '~'));
    }

    public function testAKeyIsFoundWholeInAShortTableToo(): void
    {
        self::assertNull(Cldr::find('', 'en'));
        self::assertSame('en-Latn-US', Cldr::find('en=en-Latn-US', 'en'));
        self::assertSame('1', Cldr::find('a=1 b=2', 'a'));
        self::assertSame('2', Cldr::find('a=1 b=2', 'b'));
        self::assertSame('2', Cldr::find('ab=1 b=2', 'b'));
        self::assertNull(Cldr::find('ab=1 b=2', 'a'));
        self::assertNull(Cldr::find('a=b', 'b'));
        self::assertNull(Cldr::find('a=1 b=2', 'c'));
    }

    public function testTheLikelyLanguageOfAKeyIsItsOwn(): void
    {
        foreach (explode(' ', Cldr::line('likely', 'tags')) as $word) {
            [$key, $value] = explode('=', $word, 2);
            $language = explode('-', $key)[0];
            $found = explode('-', $value)[0];
            self::assertSame($language === 'und' ? $found : $language, $found, $key);
            self::assertSame($found === 'und' ? null : $found, Cldr::likely($key)[0] ?? null, $key);
        }
    }

    public function testOnlyARuleOfVariantsPutsVariantsIn(): void
    {
        $variant = static fn(string $subtag): bool => preg_match(
            '/^(?:[0-9][a-z0-9]{3}|[a-z0-9]{5,8})$/Di',
            $subtag,
        ) === 1;
        foreach (explode(' ', Cldr::line('aliases', 'rules')) as $word) {
            [$type, $replacements] = explode('=', $word, 2);
            $hasVariant = \count(array_filter(\array_slice(explode('-', $type), 1), $variant)) > 0;
            foreach (explode(',', $replacements) as $replacement) {
                $putsVariant = \count(array_filter(\array_slice(explode('-', $replacement), 1), $variant)) > 0;
                self::assertTrue($hasVariant || !$putsVariant, $word);
            }
        }
    }

    public function testNoRuleHasMoreThanTwoSubtags(): void
    {
        foreach (explode(' ', Cldr::line('aliases', 'rules')) as $word) {
            $type = explode('=', $word)[0];
            $subtags = array_filter(explode('-', $type), static fn(string $subtag): bool => $subtag !== 'und');
            self::assertContains(\count($subtags), [1, 2], $type);
        }
    }

    public function testALanguageOfThreeLettersIsFoundByItsBit(): void
    {
        self::assertSame('LatnNG', Cldr::three('aaa'));
        self::assertSame('MlymIN', Cldr::three('aaf'));
        self::assertSame('LatnUS', Cldr::three('aaq'));
        self::assertSame('CyrlRU', Cldr::three('abq'));
        self::assertSame('LatnTR', Cldr::three('zza'));
        self::assertSame('HaniCN', Cldr::three('zzj'));
        self::assertNull(Cldr::three('aaj'));
        self::assertNull(Cldr::three('zzz'));
        self::assertNull(Cldr::three('avk'), 'a region of three digits makes a word of its own');
        foreach (['', 'aa', 'aaaa', 'AAA', 'a1a', "aaa\n"] as $not) {
            self::assertNull(Cldr::three($not), $not);
        }
        $set = 0;
        foreach (str_split(Cldr::line('likely', 'languages-3')) as $digit) {
            $set += substr_count(decbin((int) hexdec($digit)), '1');
        }
        self::assertSame($set * 6, \strlen(Cldr::line('likely', 'languages')));
    }

    public function testWhatIsLikelyIsFoundInEitherTable(): void
    {
        self::assertSame([null, 'Cpmn', 'CY'], Cldr::likely('und-Cpmn'));
        self::assertSame(['es', 'Latn', '419'], Cldr::likely('und-419'));
        self::assertSame(['en', 'Latn', 'US'], Cldr::likely('und'));
        self::assertSame(['aaf', 'Mlym', 'IN'], Cldr::likely('aaf'));
        self::assertSame(['avk', 'Latn', '001'], Cldr::likely('avk'));
        self::assertNull(Cldr::likely('zh-Hans'));
        self::assertNull(Cldr::likely('qaa'));
    }

    public function testAnAliasIsFoundByItsType(): void
    {
        self::assertSame('tlh', Cldr::legacy('i-klingon'));
        self::assertNull(Cldr::legacy('art-lojban'));
        self::assertSame('jbo', Cldr::rule('art-lojban'));
        self::assertSame('und-RS,und-ME', Cldr::rule('und-yu'));
        self::assertNull(Cldr::rule('no'));
    }

    /** @return iterable<array{string, string}> */
    public static function canonical(): iterable
    {
        yield ['iw', 'he'];
        yield ['IW-il', 'he-IL'];
        yield ['eng', 'en'];
        yield ['cmn-TW', 'zh-TW'];
        yield ['tl', 'fil'];
        yield ['no', 'no'];
        yield ['nb', 'nb'];
        yield ['no-bok', 'nb'];
        yield ['no-NO-nynorsk', 'nn-NO'];
        yield ['sh', 'sr-Latn'];
        yield ['sh-Arab-AQ', 'sr-Arab-AQ'];
        yield ['cnr-AL', 'sr-AL'];
        yield ['i-default', 'en-x-i-default'];
        yield ['zh-cmn-Hans', 'zh-Hans'];
        yield ['art-lojban', 'jbo'];
        yield ['zh-hakka', 'hak'];
        yield ['zh-yue-HK', 'yue-HK'];
        yield ['zh-cmn-CN', 'zh-CN'];
        yield ['en-840', 'en-US'];
        yield ['und-Qaai', 'und-Zinh'];
        yield ['el-polytoni', 'el-polyton'];
        yield ['sgn-BR', 'bzs'];
        yield ['und-aaland', 'und-AX'];
        yield ['sv-aaland', 'sv-AX'];
        yield ['fi-FI-aaland', 'fi-FI'];
        yield ['ja-Latn-fonipa-hepburn-heploc', 'ja-Latn-alalc97-fonipa'];
        yield ['ja-Latn-alalc97-hepburn-heploc', 'ja-Latn-alalc97'];
        yield ['de-fonipa-1996', 'de-1996-fonipa'];
        yield ['ru-SU', 'ru-RU'];
        yield ['hy-SU', 'hy-AM'];
        yield ['en-SU', 'en-RU'];
        yield ['und-SU', 'und-RU'];
        yield ['sr-Latn-YU', 'sr-Latn-RS'];
        yield ['uz-Cyrl-SU', 'uz-Cyrl-UZ'];
        yield ['qaa-SU', 'qaa-RU'];
        yield ['iw-u-nu-hebr-ca-hebrew', 'he-u-nu-hebr-ca-hebrew'];
        yield ['x-ours', 'und-x-ours'];
        yield ['Hant-TW', 'und-Hant-TW'];
        yield ['latn', 'und-Latn'];
        yield ['en-GB-oed', 'en-GB-oxendict'];
        yield ['ku-Cyrl-172', 'ku-Cyrl-AM'];
        yield ['und-Armn-172', 'und-Armn-AM'];
        yield ['ug-Cyrl-172', 'ug-Cyrl-KZ'];
        // Fourteen rounds, a rule for each subtag.
        yield [
            'sh-Qaai-SU-aaland-arevela-arevmda-bokmal-hakka-heploc-lojban-nynorsk-polytoni-saaho-xiang',
            'sr-Zinh-RU-alalc97-polyton',
        ];
    }

    #[DataProvider('canonical')]
    public function testATagIsMadeCanonicalAsCldrSays(string $text, string $canonical): void
    {
        self::assertSame($canonical, (string) Likely::canonical(Tag::parse($text))->tag());
    }

    /** @return iterable<array{string, Fault, string}> */
    public static function refused(): iterable
    {
        yield ['en-yue', Fault::Unregistered, 'yue'];
        yield ['Abcd-Latn', Fault::Malformed, 'Latn'];
        yield ['qaa', Fault::NoLikelySubtags, 'qaa'];
        yield ['i-klingon', Fault::NoLikelySubtags, 'tlh'];
        yield ['xyz-DE', Fault::NoLikelySubtags, 'xyz'];
    }

    #[DataProvider('refused')]
    public function testATagThatCannotBeMaximizedSaysWhy(string $text, Fault $fault, string $subtag): void
    {
        foreach ([Tag::parse($text)->maximize(...), Tag::parse($text)->minimize(...)] as $answer) {
            try {
                $answer();
                self::fail("{$text} is refused");
            } catch (TagError $error) {
                self::assertSame([$fault, $subtag], [$error->fault, $error->subtag]);
            }
        }
    }

    public function testAFirstSubtagOfFourLettersCanMakeATagTooLong(): void
    {
        $long = Tag::parse('abcd-x-' . implode('-', array_fill(0, 13, 'abcdefgh')) . '-ab');
        $this->expectExceptionObject(new TagError(Fault::TooLong));
        Likely::canonical($long);
    }

    public function testWhatIsTakenAwayNeedsNoRoom(): void
    {
        $long = Tag::parse('en-x-' . implode('-', array_fill(0, 13, 'abcdefgh')) . '-abcdef');
        self::assertSame((string) $long, (string) $long->minimize());
        $this->expectExceptionObject(new TagError(Fault::TooLong));
        $long->maximize();
    }

    public function testAMessageSaysWhichLanguage(): void
    {
        self::assertSame(
            'no script or region is known to be likely for "qaa"',
            new TagError(Fault::NoLikelySubtags, 'qaa')->getMessage(),
        );
        $none = new TagError(Fault::from('not_utf8'));
        self::assertSame('the language tag is not UTF-8', $none->getMessage(), 'which names no part of it');
        self::assertNull($none->subtag);
    }

    /**
     * Held over every key of the `tags` line and every twenty-fifth language of the bitmap,
     * and some with a region added that CLDR does not pair with them.
     */
    public function testALikelyTagComesBackTheSame(): void
    {
        $keys = array_map(
            static fn(string $word): string => explode('=', $word)[0],
            explode(' ', Cldr::line('likely', 'tags')),
        );
        foreach (range(0, 26 ** 3 - 1, 25) as $at) {
            $word = \chr(97 + intdiv($at, 676)) . \chr(97 + intdiv($at, 26) % 26) . \chr(97 + $at % 26);
            if (Cldr::three($word) !== null) {
                $keys[] = $word;
            }
        }
        $read = 0;
        foreach ($keys as $at => $key) {
            foreach ($at % 10 === 0 ? [$key, "{$key}-AQ"] : [$key] as $text) {
                try {
                    $tag = Tag::parse($text);
                } catch (TagError) {
                    continue;
                }
                $max = $tag->maximize();
                $min = $tag->minimize();
                self::assertSame((string) $max, (string) $min->maximize(), $text);
                self::assertSame((string) $min, (string) $max->minimize(), $text);
                ++$read;
            }
        }
        self::assertGreaterThan(800, $read);
    }
}
