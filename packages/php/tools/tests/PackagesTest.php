<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use FilesystemIterator;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Package;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RecursiveDirectoryIterator;
use RecursiveIteratorIterator;
use ReflectionClass;
use ReflectionNamedType;
use ReflectionParameter;
use ReflectionType;
use ReflectionUnionType;
use SensitiveParameter;
use SplFileInfo;

/** What is true of every package, so that no package has to remember it. */
final class PackagesTest extends TestCase
{
    /**
     * Parameters that hold text and no credential, because a programmer wrote it: names,
     * patterns, headers. Every other one is kept out of stack traces.
     */
    private const array WRITTEN_BY_A_PROGRAMMER = [
        'algorithm', 'audience', 'byte', 'code', 'codes', 'commands', 'docs', 'endings', 'entries', 'extension', 'file',
        'header', 'index', 'issuers', 'keyPrefix', 'kind', 'marker', 'means', 'message', 'name', 'names', 'optional',
        'pattern', 'prefix', 'proof', 'reason', 'refusals', 'required', 'retired', 'rule', 'separator', 'settings',
        'shapes', 'spans', 'title', 'todo', 'type', 'unread', 'what', 'word', 'words',
    ];

    /**
     * The components the extension is built with (SPEC 2.3). A package of one of them asks
     * the extension whether it may answer for it, and a package of any other has nothing to ask.
     */
    private const array IN_THE_EXTENSION = ['locale', 'messageformat', 'redact', 'statement', 'webhook'];

    /** @return iterable<string, array{Package}> */
    public static function packages(): iterable
    {
        foreach (Package::all() as $package) {
            if ($package->component !== 'tools') {
                yield $package->component => [$package];
            }
        }
    }

    public function testEveryPackageIsFoundByItsManifest(): void
    {
        $tools = array_column(Package::all(), null, 'component')['tools'] ?? null;
        self::assertSame(\dirname(__DIR__), $tools?->directory);
        self::assertSame(
            ['Lunarlight\Tools\\' => \dirname(__DIR__) . '/src/', 'Lunarlight\Tools\Tests\\' => __DIR__ . '/'],
            $tools->namespaces(),
        );
    }

    #[DataProvider('packages')]
    public function testAPackageNeedsPhpAndNothingElse(Package $package): void
    {
        self::assertSame("nightworksio/lunarlight-{$package->component}", $package->manifest['name']);
        $require = $package->manifest['require'];
        self::assertIsArray($require);
        self::assertSame('^8.4', $require['php']);
        foreach (array_keys($require) as $needed) {
            self::assertMatchesRegularExpression('/^(php|ext-(json|openssl|sodium))$/D', (string) $needed);
        }
        self::assertArrayNotHasKey('require-dev', $package->manifest, 'the tools are in packages/php/tools');
        $scripts = ['check' => "../tools/run.sh {$package->component} check"];
        if (is_dir(Files::repository("vectors/{$package->component}"))) {
            $scripts['vectors'] = "../tools/run.sh {$package->component} vectors";
        }
        self::assertSame(
            $scripts,
            $package->manifest['scripts'],
            'a package with vectors runs them, and one without has none to run',
        );
    }

    /** One check that differs between packages would be one of them delegating to another engine. */
    #[DataProvider('packages')]
    public function testThePackageAsksForItsOwnVersionAsEveryOtherDoes(Package $package): void
    {
        $path = "{$package->directory}/src/Internal/Extension.php";
        if (!\in_array($package->component, self::IN_THE_EXTENSION, true)) {
            self::assertFileDoesNotExist($path, 'the extension is not built with this component');

            return;
        }
        $name = explode('\\', (string) array_key_first($package->namespaces()))[1];
        $source = Files::read($path);
        self::assertSame(
            str_replace(
                ['Lunarlight\Redact', '_REDACT_'],
                ["Lunarlight\\{$name}", '_' . strtoupper($package->component) . '_'],
                Files::read(\dirname(__DIR__, 2) . '/redact/src/Internal/Extension.php'),
            ),
            $source,
        );
        $version = preg_match('/^version = "(.+)"$/m', Files::read(Files::repository('Cargo.toml')), $found) === 1
            ? $found[1] : '';
        self::assertStringContainsString("VERSION = '{$version}'", $source);
    }

    #[DataProvider('packages')]
    public function testNoTextReachesAStackTrace(Package $package): void
    {
        $shown = [];
        foreach (self::classes($package) as $class) {
            foreach ($class->getMethods() as $method) {
                if (!$method->isUserDefined() || $method->getDeclaringClass()->getName() !== $class->getName()) {
                    continue;
                }
                foreach ($method->getParameters() as $parameter) {
                    if (self::isShown($parameter)) {
                        $shown[] = "{$class->getName()}::{$method->getName()}(\${$parameter->getName()})";
                    }
                }
            }
        }

        self::assertSame([], $shown, 'give it #[\SensitiveParameter]');
    }

    private static function isShown(ReflectionParameter $parameter): bool
    {
        return self::holdsText($parameter->getType())
            && $parameter->getAttributes(SensitiveParameter::class) === []
            && !\in_array($parameter->getName(), self::WRITTEN_BY_A_PROGRAMMER, true);
    }

    private static function holdsText(?ReflectionType $type): bool
    {
        if ($type instanceof ReflectionUnionType) {
            return array_any($type->getTypes(), self::holdsText(...));
        }

        return !$type instanceof ReflectionNamedType
            || \in_array($type->getName(), ['array', 'iterable', 'mixed', 'string', 'Throwable'], true);
    }

    /** @return iterable<ReflectionClass<object>> */
    private static function classes(Package $package): iterable
    {
        $files = new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator("{$package->directory}/src", FilesystemIterator::SKIP_DOTS),
        );
        foreach ($files as $file) {
            self::assertInstanceOf(SplFileInfo::class, $file);
            $path = substr($file->getPathname(), \strlen("{$package->directory}/src/"), -\strlen('.php'));
            $class = array_key_first($package->namespaces()) . str_replace('/', '\\', $path);
            self::assertTrue(class_exists($class) || interface_exists($class), "{$class} is not where it says");
            $class = new ReflectionClass($class);
            self::assertTrue($class->isFinal() || $class->isInterface(), "{$class->getName()} can be extended");
            yield $class;
        }
    }
}
