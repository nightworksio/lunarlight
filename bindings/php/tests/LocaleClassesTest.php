<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use InvalidArgumentException;
use Lunarlight\Locale\Fault;
use Lunarlight\Locale\Languages;
use Lunarlight\Locale\Range;
use Lunarlight\Locale\Spelling;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use stdClass;
use Throwable;
use TypeError;

/**
 * `Fault`, `TagError` and `Spelling` of `Lunarlight\Locale\`, which the extension declares: a
 * refusal says what the engine says of it, whether the engine or a caller makes it. A tag or a
 * range is taken as its object alone, and its text is refused by name.
 */
final class LocaleClassesTest extends TestCase
{
    public function testEachFaultIsNamedAsTheEngineNamesIt(): void
    {
        self::assertSame(
            ['too_long', 'malformed', 'repeated', 'unregistered', 'unspellable', 'no_likely_subtags', 'not_utf8'],
            array_column(Fault::cases(), 'value'),
        );
    }

    /** @return iterable<string, array{Closure(): mixed}> each refusal of the engine, by its fault */
    public static function refused(): iterable
    {
        yield 'too_long' => [static fn(): Tag => Tag::parse(str_repeat('a', 129))];
        yield 'malformed' => [static fn(): Tag => Tag::parse('en--US')];
        yield 'repeated' => [static fn(): Tag => Tag::parse('de-1996-1996')];
        yield 'unregistered' => [static function (): void {
            Tag::parse('zzz')->validate();
        }];
        yield 'unspellable' => [static fn(): string => Spelling::Posix->write(Tag::parse('zh-Hant-TW-x-a'))];
        yield 'no_likely_subtags' => [static fn(): Tag => Tag::parse('qaa')->maximize()];
        yield 'not_utf8' => [static fn(): Tag => Tag::parse("\xff")];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refused')]
    public function testARefusalOfTheEngineIsOneACallerCanMake(Closure $refused): void
    {
        try {
            $refused();
            self::fail('it was taken');
        } catch (TagError $error) {
            // @phpstan-ignore staticMethod.alreadyNarrowedType (the extension is held to what the stub declares)
            self::assertInstanceOf(InvalidArgumentException::class, $error);
            $made = new TagError($error->reason, $error->subtag);
            self::assertSame($error->getMessage(), $made->getMessage());
            self::assertSame($error->subtag, $made->subtag);
            self::assertSame($this->dataName(), $error->reason->value);
        }
    }

    public function testATagErrorQuotesItsSubtagAsRustDoes(): void
    {
        $error = new TagError(Fault::Malformed, "a\"b\n");
        self::assertSame('"a\\"b\\n" cannot be where it is in a language tag', $error->getMessage());
        self::assertSame(Fault::Malformed, $error->reason);
        self::assertSame("a\"b\n", $error->subtag);
        self::assertSame(['id' => 'locale.tag.malformed', 'arguments' => ['subtag' => null]], $error->said());
        $long = (new TagError(Fault::TooLong))->said();
        self::assertSame('locale.tag.too_long', $long['id'] ?? null);
        self::assertIsInt($long['arguments']['most'] ?? null);
        self::assertSame('"" cannot be where it is in a language tag', (new TagError(Fault::Malformed))->getMessage());
        self::assertNull((new TagError(Fault::TooLong))->subtag);
        self::assertTrue((new ReflectionClass(TagError::class))->isFinal());
    }

    public function testWhatATagErrorHoldsIsReadAndNeverWritten(): void
    {
        $error = new TagError(Fault::Repeated, 'x');
        self::assertTrue(isset($error->reason, $error->subtag));
        foreach ([
            // @phpstan-ignore assign.propertyProtectedSet, assign.propertyType (a write that is refused)
            'a write' => static fn() => $error->reason = null,
            'a property of its own' => static function () use ($error): void {
                // @phpstan-ignore property.notFound (a write that is refused)
                $error->more = 1;
            },
            'serialize' => static fn(): string => serialize($error),
            'clone' => static fn(): object => clone $error,
        ] as $at => $write) {
            try {
                $write();
                self::fail("{$at} was taken");
            } catch (Throwable $refused) {
                self::assertNotInstanceOf(TypeError::class, $refused, $refused->getMessage());
            }
        }
        self::assertSame(Fault::Repeated, $error->reason);
    }

    public function testACaseOfSpellingReadsAndWritesItsSystemsSpelling(): void
    {
        self::assertSame(['posix', 'android', 'underscored', 'bcp47'], array_column(Spelling::cases(), 'value'));
        $tag = Tag::parse('pt-BR');
        self::assertSame('pt_BR', Spelling::Posix->write($tag));
        self::assertSame('pt-rBR', Spelling::Android->write($tag));
        self::assertSame('pt_BR', Spelling::Underscored->write($tag));
        self::assertSame('sr-Latn-RS', (string) Spelling::Posix->read('sr_RS@latin'));
        self::assertSame('sr-Latn', (string) Spelling::Android->read('b+sr+Latn'));
        try {
            Spelling::Posix->read('de_DE@euro');
            self::fail('a currency was read as a language');
        } catch (TagError $error) {
            self::assertSame(Fault::Unspellable, $error->reason);
            self::assertSame('euro', $error->subtag);
        }
    }

    public function testANameIsReadInWhicheverSystemWroteIt(): void
    {
        [$tag, $spelling] = Spelling::readAny('pt-rBR');
        self::assertSame('pt-BR', (string) $tag);
        self::assertSame(Spelling::Android, $spelling);
        self::assertInstanceOf(Tag::class, $tag);
        [$tag, $spelling] = Spelling::readAny('zh_Hant_TW');
        self::assertSame(['zh-Hant-TW', Spelling::Underscored], [(string) $tag, $spelling]);
        self::assertSame([0, 1], array_keys(Spelling::readAny('pt')));
        try {
            Spelling::readAny('de_DE@euro');
            self::fail('a currency was read as a language');
        } catch (TagError $error) {
            self::assertSame(Fault::Unspellable, $error->reason);
            self::assertSame('euro', $error->subtag);
        }
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>}> */
    public static function misused(): iterable
    {
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a fault by its name' => [static fn(): TagError => new TagError('malformed'), TypeError::class];
        yield 'a subtag that is no text' => [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): TagError => new TagError(Fault::Malformed, 1),
            TypeError::class,
        ];
        // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
        yield 'no fault' => [static fn(): TagError => new TagError(), ArgumentCountError::class];
        yield 'more' => [
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            static fn(): TagError => new TagError(Fault::Malformed, 'x', 1),
            ArgumentCountError::class,
        ];
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a text that is none' => [static fn(): Tag => Spelling::Posix->read(1), TypeError::class];
        // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
        yield 'nothing to read' => [static fn(): Tag => Spelling::Posix->read(), ArgumentCountError::class];
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a tag that is none' => [static fn(): string => Spelling::Posix->write(new stdClass()), TypeError::class];
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a tag by its text' => [static fn(): string => Spelling::Posix->write('pt-BR'), TypeError::class];
        // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
        yield 'nothing to write' => [static fn(): string => Spelling::Posix->write(), ArgumentCountError::class];
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        yield 'a name that is none' => [static fn(): array => Spelling::readAny(1), TypeError::class];
        // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
        yield 'no name to read' => [static fn(): array => Spelling::readAny(), ArgumentCountError::class];
    }

    public function testATagOrARangeByItsTextIsRefusedByName(): void
    {
        foreach ([
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a Tag was expected' => static fn(): array => Languages::filter([Range::parse('*')], ['en']),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a Range was expected' => static fn(): array => Languages::filter(['*'], [Tag::parse('en')]),
        ] as $message => $refused) {
            try {
                $refused();
                self::fail("{$message}, and it was taken");
            } catch (TypeError $error) {
                self::assertSame($message, $error->getMessage());
            }
        }
    }

    /**
     * @param Closure(): mixed $call
     * @param class-string<Throwable> $thrown
     */
    #[DataProvider('misused')]
    public function testWhatIsNotItsTypeIsRefusedAsPhpRefusesIt(Closure $call, string $thrown): void
    {
        try {
            $call();
            self::fail('it was taken');
        } catch (Throwable $refused) {
            self::assertSame($thrown, $refused::class, $refused->getMessage());
        }
    }
}
