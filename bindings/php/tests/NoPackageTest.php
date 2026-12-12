<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Composer\Autoload\ClassLoader;
use PHPUnit\Framework\TestCase;

/**
 * The tests of the extension load no file of a Composer package of this repository: what they
 * test is the extension, and nothing beside it answers in its stead. The stubs of
 * `nightworksio/lunarlight` declare the extension's classes again, which StubTest reads in a PHP
 * of its own, and declared beside the extension one of them is an error.
 */
final class NoPackageTest extends TestCase
{
    /** The packages, none of whose files the extension's tests load. */
    private const string PACKAGES = '/packages/php/';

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
