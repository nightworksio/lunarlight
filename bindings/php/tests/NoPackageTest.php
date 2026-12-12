<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Composer\Autoload\ClassLoader;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * The tests of the extension load no Composer package of this repository, neither its classes
 * nor its tools: what they test is the extension, and nothing beside it answers in its stead.
 */
final class NoPackageTest extends TestCase
{
    /** The packages, each of whose classes is one the extension's tests have no way to load. */
    private const string PACKAGES = '/packages/php/';

    /** @return array<string, array{string}> */
    public static function packageClasses(): array
    {
        return [
            'a tool of the packages' => ['Lunarlight\\Tools\\VectorsTestCase'],
            "a package's test double" => ['Lunarlight\\Webhook\\Tests\\FakeSeen'],
            "a class of a package's own" => ['Lunarlight\\Webhook\\OpenId'],
            'a class of a package the extension has no class of' => ['Lunarlight\\Secret\\Secret'],
        ];
    }

    #[DataProvider('packageClasses')]
    public function testAClassOfAPackageCannotBeLoaded(string $class): void
    {
        self::assertFalse(class_exists($class), $class);
    }

    public function testEveryDirectoryALoaderReadsIsTheTestsOwn(): void
    {
        $loaders = ClassLoader::getRegisteredLoaders();
        self::assertNotSame([], $loaders);
        foreach ($loaders as $vendor => $loader) {
            self::assertSame(__DIR__ . '/vendor', $vendor);
            foreach ($loader->getPrefixesPsr4() as $prefix => $directories) {
                foreach ($directories as $directory) {
                    self::assertStringStartsWith(__DIR__ . '/', $this->real($directory) . '/', $prefix);
                }
            }
            self::assertSame([], $loader->getFallbackDirsPsr4());
            self::assertSame([], $loader->getFallbackDirs());
        }
    }

    public function testNoFileOfAPackageIsLoaded(): void
    {
        $repository = \dirname(__DIR__, 3);
        foreach (get_included_files() as $file) {
            self::assertStringStartsNotWith($repository . self::PACKAGES, $file);
        }
    }

    /** `directory` with each `..` and link in it resolved, as the files loaded from it are named. */
    private function real(string $directory): string
    {
        $real = realpath($directory);
        self::assertIsString($real, $directory);

        return $real;
    }
}
