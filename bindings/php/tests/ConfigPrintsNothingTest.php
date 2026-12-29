<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Config;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;

/**
 * Nothing a class of `Lunarlight\Config\` holds can be printed (AGENTS.md rule 3), as
 * NothingPrintsTest holds every other class the extension registers: each made holding a credential,
 * printed every way PHP prints an object and refused by `serialize`.
 */
final class ConfigPrintsNothingTest extends TestCase
{
    private const string SECRET = 'n0t-a-real-one-4u';

    /**
     * Every class of config the extension registers, as {@see NothingPrintsTest::made()} lists
     * those of the other components.
     *
     * @return array<class-string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        $dotenv = static fn(): Config\Dotenv => Config\Dotenv::read('KEY=' . self::SECRET . "\n");

        return array_map(static fn(Closure $made): array => [$made, self::SECRET], [
            // The setting a refusal is about is a key of the file, so it is as hidden as a value.
            Config\ConfigError::class => static fn(): object => Printing::thrown(
                static function () use ($dotenv): void {
                    $dotenv()->set(self::SECRET, 'x');
                },
            ),
            Config\Limits::class => static fn(): object => new Config\Limits(),
            Config\Dotenv::class => $dotenv,
            Config\DotenvValue::class => static fn(): object => $dotenv()->get('KEY') ?? self::fail('a value'),
            Config\Ini::class => static fn(): object => Config\Ini::read('key=' . self::SECRET . "\n"),
            Config\IniValue::class => static fn(): object => Config\IniValue::text(self::SECRET),
            Config\Php::class => static fn(): object => Config\Php::read(
                "<?php return ['key' => '" . self::SECRET . "'];",
            ),
            Config\PhpValue::class => static fn(): object => Config\PhpValue::text(self::SECRET),
            Config\Regions::class => static fn(): object => new Config\Regions('# > ', '# < ', self::SECRET),
            Config\Marker::class => static fn(): object => new Config\Marker(self::SECRET),
            Config\Checked::class => static function (): object {
                $marker = new Config\Marker('# ours ');

                return $marker->check($marker->mark(self::SECRET));
            },
        ]) + [Config\Path::class => [null, self::SECRET]];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    public function testOnlyItsFactoriesMakeAFileOrAValue(): void
    {
        $classes = [
            Config\Dotenv::class, Config\Ini::class, Config\IniValue::class, Config\Php::class, Config\PhpValue::class,
        ];
        foreach ($classes as $class) {
            $object = (self::made()[$class][0] ?? self::fail($class))();
            $constructor = new ReflectionMethod($class, '__construct');
            self::assertTrue($constructor->isPrivate(), $class);
            $refused = Printing::thrown(static fn(): mixed => $constructor->invoke($object));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }
}
