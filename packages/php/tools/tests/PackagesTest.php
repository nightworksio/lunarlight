<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Exception;
use FilesystemIterator;
use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Refused;
use Lunarlight\Secret\HoldsSecret;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Package;
use Lunarlight\Tools\VectorsTestCase;
use PhpParser\Node;
use PhpParser\Node\Attribute;
use PhpParser\Node\AttributeGroup;
use PhpParser\Node\ComplexType;
use PhpParser\Node\Expr\ArrowFunction;
use PhpParser\Node\Expr\Closure;
use PhpParser\Node\Expr\Variable;
use PhpParser\Node\FunctionLike;
use PhpParser\Node\Identifier;
use PhpParser\Node\Name;
use PhpParser\Node\NullableType;
use PhpParser\Node\Param;
use PhpParser\Node\UnionType;
use PhpParser\NodeFinder;
use PhpParser\ParserFactory;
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
use Stringable;

/** What is true of every package, so that no package has to remember it. */
final class PackagesTest extends TestCase
{
    /**
     * Parameters that hold text and no credential, because a programmer wrote it: names,
     * patterns, headers. Every other one is kept out of stack traces.
     */
    private const array WRITTEN_BY_A_PROGRAMMER = [
        'algorithm', 'algorithms', 'audience', 'audiences', 'byte', 'code', 'codes', 'commands', 'component', 'docs',
        'endings', 'entries', 'extension', 'file', 'header', 'index', 'issuer', 'issuers', 'keyPrefix', 'kind',
        'marker', 'means', 'message', 'name', 'names', 'optional', 'or', 'party', 'pattern', 'prefix', 'proof',
        'reason', 'refusals', 'required', 'retired', 'rule', 'separator', 'settings', 'shapes', 'spans', 'title',
        'todo', 'type', 'unread', 'what', 'word', 'words',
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

    /** The rows of the table, which place each crate, kept in a file of their own. */
    private const string ROWS = 'crates/lunarlight-arch/src/table/rows.rs';

    /**
     * The packages that are no component and have no crate: what the packages share among
     * themselves and promise nobody else. Each needs PHP alone, and any package may need it.
     */
    private const array BELOW_EVERY_LAYER = ['bytes'];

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
        yield 'what the packages share' => ['secret', 'nightworksio/lunarlight-bytes', 'self.version', null];
        yield 'another version of that' => [
            'secret', 'nightworksio/lunarlight-bytes', '^0.1', 'a component moves with the one that needs it',
        ];
        yield 'what the packages share needs none of them' => [
            'bytes', 'nightworksio/lunarlight-secret', 'self.version', 'secret is not in a layer below bytes',
        ];
        yield 'nor itself' => [
            'bytes', 'nightworksio/lunarlight-bytes', 'self.version', 'bytes is not in a layer below bytes',
        ];
        yield 'another version of one' => [
            'cassette', 'nightworksio/lunarlight-problem', '^0.1', 'a component moves with the one that needs it',
        ];
        yield 'a component in its own layer' => [
            'cassette', 'nightworksio/lunarlight-doctor', 'self.version', 'doctor is not in a layer below cassette',
        ];
        yield 'a component in a higher layer' => [
            'redact', 'nightworksio/lunarlight-cassette', 'self.version', 'cassette is not in a layer below redact',
        ];
        yield 'the component an adapter implements' => [
            'crypto-rustcrypto', 'nightworksio/lunarlight-crypto', 'self.version', null,
        ];
        yield 'an adapter of a component in a lower layer' => [
            'webhook', 'nightworksio/lunarlight-crypto-rustcrypto', 'self.version', null,
        ];
        yield 'an adapter of a component in its own layer' => [
            'crypto', 'nightworksio/lunarlight-crypto-rustcrypto', 'self.version',
            'crypto-rustcrypto is not in a layer below crypto',
        ];
        yield 'another version of the component an adapter implements' => [
            'crypto-rustcrypto', 'nightworksio/lunarlight-crypto', '^0.1',
            'a component moves with the one that needs it',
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
        if (preg_match('/^nightworksio\/lunarlight-([a-z]+(?:-[a-z]+)*)$/D', $needed, $named) !== 1) {
            return 'a package needs PHP and nothing else';
        }
        // An adapter is in the layer of the component it implements, and needs that component.
        if ((self::adapters()[$component] ?? null) === $named[1]) {
            return $version === 'self.version' ? null : 'a component moves with the one that needs it';
        }
        $layers = array_fill_keys(self::BELOW_EVERY_LAYER, -1) + self::layers();
        $layer = $layers[$named[1]] ?? \PHP_INT_MAX;
        if ($layer >= ($layers[$component] ?? 0)) {
            return "{$named[1]} is not in a layer below {$component}";
        }

        return $version === 'self.version' ? null : 'a component moves with the one that needs it';
    }

    /** The table's source: its types and constants, and the rows that place each crate. */
    private static function table(): string
    {
        return Files::read(Files::repository(self::LAYERS)) . "\n" . Files::read(Files::repository(self::ROWS));
    }

    /**
     * The layer of each component, as a number that is lower for a lower layer: the order of
     * the variants of `Layer`, and the row that places the component's crate.
     *
     * @return array<string, int>
     */
    private static function layers(): array
    {
        $source = self::table();
        self::assertSame(1, preg_match('/^pub enum Layer \{(.*?)^\}/ms', $source, $enum));
        self::assertGreaterThan(0, preg_match_all('/^    (\w+),$/m', $enum[1], $variants));
        $order = array_flip($variants[1]);
        self::assertGreaterThan(0, preg_match_all(
            '/\b(?:core|ambient)\(\s*(?:"lunarlight-([a-z-]+)"|([A-Z_]+))\s*,\s*Layer::(\w+)/',
            $source,
            $rows,
            PREG_SET_ORDER,
        ));
        // A row names its crate, or a constant of the table that does: `PORT` is `port`.
        preg_match_all('/^(?:pub )?const ([A-Z_]+): &str = "lunarlight-([a-z0-9-]+)";$/m', $source, $named);
        $constants = array_combine($named[1], $named[2]);
        $layers = [];
        foreach ($rows as [, $crate, $constant, $layer]) {
            $layers[$crate !== '' ? $crate : $constants[$constant]] = $order[$layer];
        }
        foreach (self::adapters() as $adapter => $component) {
            $layers[$adapter] = $layers[$component] ?? \PHP_INT_MAX;
        }

        return $layers;
    }

    /**
     * The component each runtime adapter implements, by the adapter: the rows of the table that
     * place a crate as an adapter of another.
     *
     * @return array<string, string>
     */
    private static function adapters(): array
    {
        $source = self::table();
        preg_match_all(
            '/(?:Row::new|\badapter)\(\s*"lunarlight-([a-z-]+)",\s*Layer::\w+,\s*(?:Role::Adapter \{\s*of: '
                . ')?"lunarlight-([a-z-]+)"/',
            $source,
            $rows,
            PREG_SET_ORDER,
        );

        return array_column($rows, 2, 1);
    }

    /**
     * The check is one, in the package every other requires at its own version, and a package
     * asks it for its own component, or for a part of it a build may leave out, as
     * `webhook_sign`: asking for another would be handing its work to another engine.
     */
    #[DataProvider('packages')]
    public function testThePackageAsksTheExtensionForItsOwnComponent(Package $package): void
    {
        self::assertFileDoesNotExist(
            "{$package->directory}/src/Internal/Extension.php",
            'the check is the one of bytes',
        );
        $asked = [];
        $files = new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator("{$package->directory}/src", FilesystemIterator::SKIP_DOTS),
        );
        foreach ($files as $file) {
            self::assertInstanceOf(SplFileInfo::class, $file);
            preg_match_all('/Extension::answers\(([^)]*)\)/', Files::read($file->getPathname()), $found);
            $asked = [...$asked, ...$found[1]];
        }
        if ($package->component === 'bytes') {
            $version = preg_match('/^version = "(.+)"$/m', Files::read(Files::repository('Cargo.toml')), $found) === 1
                ? $found[1] : '';
            self::assertSame($version, Extension::VERSION, 'the packages are of the version the extension is built at');

            return;
        }
        if (!\in_array($package->component, self::IN_THE_EXTENSION, true)) {
            self::assertSame([], $asked, 'the extension is not built with this component');

            return;
        }
        self::assertNotSame([], $asked, 'it hands its work to the extension');
        $own = "'{$package->component}'";
        $others = array_filter(
            array_unique($asked),
            static fn(string $named): bool => $named !== $own
                && preg_match("/^'{$package->component}_[a-z]+'\$/", $named) !== 1,
        );
        self::assertContains($own, $asked);
        self::assertSame([], array_values($others), 'it asks for its own component and its parts alone');
        $requires = json_decode(Files::read("{$package->directory}/composer.json"), true, flags: JSON_THROW_ON_ERROR);
        self::assertIsArray($requires);
        self::assertIsArray($requires['require']);
        self::assertSame('self.version', $requires['require']['nightworksio/lunarlight-bytes'] ?? null);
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

        foreach (self::closureParameters($package) as $place => $parameter) {
            if (self::isShownInAClosure($parameter)) {
                $shown[] = $place;
            }
        }

        self::assertSame([], $shown, 'give it #[\SensitiveParameter]');
    }

    /** @return iterable<string, array{string, bool}> */
    public static function closures(): iterable
    {
        yield 'a text' => ['static fn(string $text): int => 1;', true];
        yield 'nothing said of its type' => ['static fn($any): int => 1;', true];
        yield 'a text or nothing' => ['function (?string $text): void {};', true];
        yield 'a list or a number' => ['static fn(array|int $either): int => 1;', true];
        yield 'a text kept out' => ['static fn(#[SensitiveParameter] string $text): int => 1;', false];
        yield 'a text kept out by its whole name' => [
            'static fn(#[\SensitiveParameter] string $text): int => 1;',
            false,
        ];
        yield 'a number' => ['static fn(int $count): int => 1;', false];
        yield 'an object' => ['static fn(Secret $key): int => 1;', false];
        yield 'both kinds of object at once' => ['static fn(Secret&Stringable $key): int => 1;', false];
        yield 'a name a programmer wrote' => ['static fn(string $name): int => 1;', false];
    }

    /**
     * A closure's parameter is in a stack trace as a method's is, so it is held to the same
     * rule: it holds no text, or keeps it out.
     */
    #[DataProvider('closures')]
    public function testAClosureSParameterIsShownWhereItHoldsText(string $code, bool $shown): void
    {
        $parsed = (new ParserFactory())->createForNewestSupportedVersion()->parse("<?php {$code}");
        self::assertIsArray($parsed);
        $closure = (new NodeFinder())->findFirst($parsed, self::isClosure(...));
        self::assertInstanceOf(FunctionLike::class, $closure);
        $parameter = $closure->getParams()[0] ?? null;
        self::assertInstanceOf(Param::class, $parameter);
        self::assertSame($shown, self::isShownInAClosure($parameter));
    }

    /**
     * Every parameter of every closure and arrow function under the package's `src`, by its file,
     * line and name.
     *
     * @return iterable<string, Param>
     */
    private static function closureParameters(Package $package): iterable
    {
        $parser = (new ParserFactory())->createForNewestSupportedVersion();
        $files = new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator("{$package->directory}/src", FilesystemIterator::SKIP_DOTS),
        );
        foreach ($files as $file) {
            self::assertInstanceOf(SplFileInfo::class, $file);
            $parsed = $parser->parse(Files::read($file->getPathname()));
            self::assertIsArray($parsed);
            $path = substr($file->getPathname(), \strlen("{$package->directory}/"));
            foreach ((new NodeFinder())->find($parsed, self::isClosure(...)) as $closure) {
                self::assertInstanceOf(FunctionLike::class, $closure);
                foreach ($closure->getParams() as $parameter) {
                    $name = $parameter->var instanceof Variable && \is_string($parameter->var->name)
                        ? $parameter->var->name
                        : '';
                    yield "{$path}:{$parameter->getStartLine()} fn(\${$name})" => $parameter;
                }
            }
        }
    }

    private static function isClosure(Node $node): bool
    {
        return $node instanceof Closure || $node instanceof ArrowFunction;
    }

    private static function isShownInAClosure(Param $parameter): bool
    {
        $name = $parameter->var instanceof Variable ? $parameter->var->name : null;
        $kept = array_any(
            $parameter->attrGroups,
            static fn(AttributeGroup $group): bool => array_any(
                $group->attrs,
                static fn(Attribute $attribute): bool => $attribute->name->toString() === SensitiveParameter::class,
            ),
        );

        return !$kept
            && !\in_array($name, self::WRITTEN_BY_A_PROGRAMMER, true)
            && self::writtenHoldsText($parameter->type);
    }

    /** Whether a type as it is written may hold a text, as {@see self::holdsText()} reads one. */
    private static function writtenHoldsText(Identifier|Name|ComplexType|null $type): bool
    {
        if ($type instanceof UnionType) {
            return array_any($type->types, self::writtenHoldsText(...));
        }
        if ($type instanceof NullableType) {
            return self::writtenHoldsText($type->type);
        }

        return $type === null
            || (($type instanceof Identifier || $type instanceof Name)
                && \in_array($type->toString(), ['array', 'iterable', 'mixed', 'string', 'Throwable'], true));
    }

    /**
     * Rust writes why each mutant is skipped in `.cargo/mutants.toml`. Here the reason stands
     * in the comment that skips it, so that a reader can tell a mutant no test can notice from
     * a test nobody wrote.
     */
    #[DataProvider('packages')]
    public function testAMutantIsLeftAloneForAReasonItSays(Package $package): void
    {
        $bare = [];
        $files = new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator("{$package->directory}/src", FilesystemIterator::SKIP_DOTS),
        );
        foreach ($files as $file) {
            self::assertInstanceOf(SplFileInfo::class, $file);
            foreach (explode("\n", Files::read($file->getPathname())) as $at => $line) {
                if (str_contains($line, '@infection-ignore') && !self::saysWhy($line)) {
                    $bare[] = substr($file->getPathname(), \strlen($package->directory) + 1) . ':' . ($at + 1);
                }
            }
        }

        self::assertSame(
            [],
            $bare,
            'write `@infection-ignore-all equivalent: ` and why no test can tell, in that comment',
        );
    }

    /** @return iterable<string, array{string, bool}> */
    public static function suppressions(): iterable
    {
        yield 'a reason within the line' => [
            '$end = /* @infection-ignore-all equivalent: the groups are a list already */ array_values($end);', true,
        ];
        yield 'a reason on a line of its own' => [
            '// @infection-ignore-all equivalent: no span starts at a break',
            true,
        ];
        yield 'nothing' => ['$reach = /* @infection-ignore-all */ 0;', false];
        yield 'nothing, on a line of its own' => ['        // @infection-ignore-all', false];
        yield 'a reason in the comment before it' => ['// The keys are a list. @infection-ignore-all', false];
        yield 'a reason after the comment' => [
            '$a = /* @infection-ignore-all */ 0; // equivalent: it reads the same',
            false,
        ];
        yield 'a reason of two words' => ['// @infection-ignore-all equivalent: it is', false];
        yield 'no word for what it is' => ['// @infection-ignore-all the groups are a list already', false];
        yield 'the other marker' => ['// @infection-ignore equivalent: the groups are a list already', false];
        yield 'one of two without a reason' => [
            'f(/* @infection-ignore-all equivalent: it reads the same */ 1, /* @infection-ignore-all */ 2);', false,
        ];
    }

    /** The rule refuses what it should, so that a suppression passing it is one that says why. */
    #[DataProvider('suppressions')]
    public function testASuppressionSaysWhyOrIsRefused(string $line, bool $says): void
    {
        self::assertSame($says, self::saysWhy($line));
    }

    /**
     * Whether every suppression in `line` is followed, in its own comment, by `equivalent:` and
     * a reason of three words or more.
     */
    private static function saysWhy(string $line): bool
    {
        $reasoned = preg_match_all('~@infection-ignore-all equivalent: [^\s*]+(?: [^\s*]+){2,}~', $line);

        return $reasoned === substr_count($line, '@infection-ignore');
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

    /**
     * Every class, interface and trait of the package. A class is final, so that no method of it
     * is written again where this test does not read it, but for an abstract one the packages
     * share among themselves (`@internal`), which only their own final classes extend.
     *
     * @return iterable<ReflectionClass<object>>
     */
    private static function classes(Package $package): iterable
    {
        $files = new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator("{$package->directory}/src", FilesystemIterator::SKIP_DOTS),
        );
        foreach ($files as $file) {
            self::assertInstanceOf(SplFileInfo::class, $file);
            $path = substr($file->getPathname(), \strlen("{$package->directory}/src/"), -\strlen('.php'));
            $class = array_key_first($package->namespaces()) . str_replace('/', '\\', $path);
            self::assertTrue(
                class_exists($class) || interface_exists($class) || trait_exists($class),
                "{$class} is not where it says",
            );
            $class = new ReflectionClass($class);
            self::assertTrue(self::isClosed($class), "{$class->getName()} can be extended");
            yield $class;
        }
    }

    /** @return iterable<string, array{class-string, bool}> */
    public static function closings(): iterable
    {
        yield 'a final class' => [self::class, true];
        yield 'an interface' => [Stringable::class, true];
        yield 'a trait' => [HoldsSecret::class, true];
        yield 'an abstract class the packages share' => [Refused::class, true];
        yield 'an abstract class for anyone' => [VectorsTestCase::class, false];
        yield 'a class' => [Exception::class, false];
    }

    /**
     * The rule refuses what it should, so that a class passing it is one no other rewrites.
     *
     * @param class-string $class
     */
    #[DataProvider('closings')]
    public function testAClassThatCanBeExtendedIsRefused(string $class, bool $closed): void
    {
        self::assertSame($closed, self::isClosed(new ReflectionClass($class)));
    }

    /** @param ReflectionClass<object> $class */
    private static function isClosed(ReflectionClass $class): bool
    {
        return $class->isFinal()
            || $class->isInterface()
            || $class->isTrait()
            || ($class->isAbstract() && str_contains((string) $class->getDocComment(), '@internal'));
    }
}
