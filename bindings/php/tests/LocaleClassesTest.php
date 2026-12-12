<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Lunarlight\Locale\Fault;
use Lunarlight\Locale\Spelling;
use Lunarlight\Locale\TagError;
use Lunarlight\Native\Locale\Tag;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;
use Throwable;
use TypeError;

/**
 * `Fault` and `Spelling` of `Lunarlight\Locale\`, which the extension declares: a case of
 * `Spelling` reads and writes as the engine does.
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

    public function testACaseOfSpellingReadsAndWritesItsSystemsSpelling(): void
    {
        self::assertSame(['posix', 'android', 'underscored'], array_column(Spelling::cases(), 'value'));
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
            self::assertSame(Fault::Unspellable, $error->fault);
            self::assertSame('euro', $error->subtag);
        }
    }

    /** @return iterable<string, array{Closure(): mixed, class-string<Throwable>}> */
    public static function misused(): iterable
    {
        yield 'a text that is none' => [static fn(): Tag => Spelling::Posix->read(1), TypeError::class];
        yield 'nothing to read' => [static fn(): Tag => Spelling::Posix->read(), ArgumentCountError::class];
        yield 'a tag that is none' => [static fn(): string => Spelling::Posix->write(new stdClass()), TypeError::class];
        yield 'a tag by its text' => [static fn(): string => Spelling::Posix->write('pt-BR'), TypeError::class];
        yield 'nothing to write' => [static fn(): string => Spelling::Posix->write(), ArgumentCountError::class];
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
