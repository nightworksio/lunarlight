<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use FilesystemIterator;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Package;
use Lunarlight\Tools\RustConstants;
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

    /** The file that places every component in its layer (SPEC 2.2), lowest first. */
    private const string LAYERS = 'crates/lunarlight-arch/src/table.rs';

    #[DataProvider('packages')]
    public function testAPackageNeedsPhpAndTheComponentsBelowIt(Package $package): void
    {
        self::assertSame("nightworksio/lunarlight-{$package->component}", $package->manifest['name']);
        $require = $package->manifest['require'];
        self::assertIsArray($require);
        self::assertSame('^8.4', $require['php']);
        foreach ($require as $needed => $version) {
            self::assertNull(self::refusal($package->component, (string) $needed, $version), (string) $needed);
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

    /** @return iterable<string, array{string, string, mixed, ?string}> */
    public static function requirements(): iterable
    {
        yield 'PHP' => ['cassette', 'php', '^8.4', null];
        yield 'an extension it may use' => ['webhook', 'ext-sodium', '*', null];
        yield 'a component in a lower layer' => ['cassette', 'nightworksio/lunarlight-redact', 'self.version', null];
        yield 'a component in the lowest layer' => ['problem', 'nightworksio/lunarlight-secret', 'self.version', null];
        yield 'another version of one' => [
            'cassette', 'nightworksio/lunarlight-problem', '^0.1', 'a component moves with the one that needs it',
        ];
        yield 'a component in its own layer' => [
            'cassette', 'nightworksio/lunarlight-doctor', 'self.version', 'doctor is not in a layer below cassette',
        ];
        yield 'a component in a higher layer' => [
            'redact', 'nightworksio/lunarlight-cassette', 'self.version', 'cassette is not in a layer below redact',
        ];
        yield 'what no layer places' => [
            'cassette', 'nightworksio/lunarlight-tools', 'self.version', 'tools is not in a layer below cassette',
        ];
        yield 'an extension it may not use' => ['locale', 'ext-intl', '*', 'a package needs PHP and nothing else'];
        yield 'a library' => ['redact', 'monolog/monolog', '^3.0', 'a package needs PHP and nothing else'];
    }

    /** The rule refuses what it should, so that a package passing it is a package that keeps it. */
    #[DataProvider('requirements')]
    public function testARequirementIsRefusedForWhatItIs(
        string $component,
        string $needed,
        mixed $version,
        ?string $refusal,
    ): void {
        self::assertSame($refusal, self::refusal($component, $needed, $version));
    }

    /** Why the package of `component` may not require `needed` at `version`, or null where it may. */
    private static function refusal(string $component, string $needed, mixed $version): ?string
    {
        if (preg_match('/^(php|ext-(json|openssl|sodium))$/D', $needed) === 1) {
            return null;
        }
        if (preg_match('/^nightworksio\/lunarlight-([a-z]+)$/D', $needed, $named) !== 1) {
            return 'a package needs PHP and nothing else';
        }
        $layers = self::layers();
        $layer = $layers[$named[1]] ?? \PHP_INT_MAX;
        if ($layer >= ($layers[$component] ?? 0)) {
            return "{$named[1]} is not in a layer below {$component}";
        }

        return $version === 'self.version' ? null : 'a component moves with the one that needs it';
    }

    /**
     * The layer of each component, as a number that is lower for a lower layer: the order of
     * the variants of `Layer`, and the row that places the component's crate.
     *
     * @return array<string, int>
     */
    private static function layers(): array
    {
        $source = Files::read(Files::repository(self::LAYERS));
        self::assertSame(1, preg_match('/^pub enum Layer \{(.*?)^\}/ms', $source, $enum));
        self::assertGreaterThan(0, preg_match_all('/^    (\w+),$/m', $enum[1], $variants));
        $order = array_flip($variants[1]);
        self::assertGreaterThan(0, preg_match_all(
            '/\b(?:core|ambient)\(\s*(?:"lunarlight-([a-z-]+)"|([A-Z_]+))\s*,\s*Layer::(\w+)/',
            $source,
            $rows,
            PREG_SET_ORDER,
        ));
        $layers = [];
        foreach ($rows as [, $crate, $constant, $layer]) {
            $name = $crate !== '' ? $crate : substr((string) RustConstants::in(self::LAYERS, $constant)[0], 11);
            $layers[$name] = $order[$layer];
        }

        return $layers;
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
