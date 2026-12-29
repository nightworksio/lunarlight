<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Toml;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;

/**
 * Nothing a class of `Lunarlight\Toml\` holds can be printed (AGENTS.md rule 3), as
 * NothingPrintsTest holds every other class the extension registers: each made holding a file of
 * settings or a value of one, printed every way PHP prints an object and refused by `serialize`.
 * The credential is made up, and spelled in two halves so that no scanner reads it as a real one.
 */
final class TomlPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** A file of settings that holds the credential, and the key path of it. */
    private const string FILE = "[server]\ntoken = \"" . self::SECRET . "\"\n";

    /** The classes only the extension makes. */
    private const array MADE_BY_IT = [Toml\Toml::class, Toml\Value::class];

    /**
     * Every class of TOML the extension registers, as {@see NothingPrintsTest::made()} lists those
     * of the other components.
     *
     * @return array<class-string, non-empty-list<(Closure(): object)|string>>
     */
    public static function made(): array
    {
        return [
            Toml\TomlError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Toml\Toml::read(self::FILE . "token = 1\n"),
                ),
                self::SECRET,
                'server',
            ],
            Toml\Limits::class => [static fn(): object => new Toml\Limits(), self::SECRET],
            Toml\Value::class => [
                static fn(): object => Toml\Value::table([['token', Toml\Value::text(self::SECRET)]]),
                self::SECRET,
            ],
            Toml\Toml::class => [static fn(): object => Toml\Toml::read(self::FILE), self::SECRET],
        ];
    }

    /** @param Closure(): object $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** A file or a value written into a text by mistake fails there, and is never a text of its own. */
    public function testAFileAndAValueHaveNoString(): void
    {
        foreach ([Toml\Toml::class, Toml\Value::class] as $class) {
            self::assertFalse(method_exists($class, '__toString'), $class);
        }
    }

    public function testOnlyTheExtensionMakesWhatItHandsOut(): void
    {
        foreach (self::MADE_BY_IT as $class) {
            $made = self::made()[$class][0];
            self::assertInstanceOf(Closure::class, $made);
            $constructor = new ReflectionMethod($class, '__construct');
            self::assertTrue($constructor->isPrivate(), $class);
            $refused = Printing::thrown(static fn(): mixed => $constructor->invoke($made()));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }
}
