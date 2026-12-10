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
use Lunarlight\Tools\Tables;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PhpParser\Node;
use PhpParser\Node\Arg;
use PhpParser\Node\ArrayItem;
use PhpParser\Node\Attribute;
use PhpParser\Node\AttributeGroup;
use PhpParser\Node\ComplexType;
use PhpParser\Node\Expr;
use PhpParser\Node\Expr\ArrowFunction;
use PhpParser\Node\Expr\Assign;
use PhpParser\Node\Expr\CallLike;
use PhpParser\Node\Expr\Closure;
use PhpParser\Node\Expr\FuncCall;
use PhpParser\Node\Expr\MethodCall;
use PhpParser\Node\Expr\PropertyFetch;
use PhpParser\Node\Expr\Variable;
use PhpParser\Node\FunctionLike;
use PhpParser\Node\Identifier;
use PhpParser\Node\Name;
use PhpParser\Node\NullableType;
use PhpParser\Node\Param;
use PhpParser\Node\Stmt\Class_;
use PhpParser\Node\UnionType;
use PhpParser\NodeFinder;
use PhpParser\NodeTraverser;
use PhpParser\NodeVisitor;
use PhpParser\NodeVisitorAbstract;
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
     * Text parameters that hold no credential, because a programmer wrote them: names and
     * patterns. A name says nothing of what a list holds, so only a parameter that is a text is
     * passed by its name, and every other one is kept out of stack traces.
     */
    private const array WRITTEN_BY_A_PROGRAMMER = [
        'algorithm', 'algorithms', 'audience', 'audiences', 'byte', 'code', 'codes', 'commands', 'component',
        'delimiter', 'docs', 'endings', 'entries', 'extension', 'file', 'index', 'issuer', 'issuers', 'keyPrefix',
        'kind', 'marker', 'means', 'message', 'name', 'names', 'optional', 'or', 'party', 'pattern', 'prefix', 'proof',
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

    /**
     * The packages that are no component and have no crate: what the packages share among
     * themselves and promise nobody else. Each needs PHP alone, and any package may need it.
     */
    private const array BELOW_EVERY_LAYER = ['bytes'];

    /** The properties a dump that reads past `__debugInfo` may show, each with why. */
    private const string DUMPED = 'packages/php/tools/dumped.txt';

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

    /**
     * The layer of each component, as a number that is lower for a lower layer: the order of the
     * layers, and the layer of the component, as the architecture's table places it (SPEC 2.2),
     * read from what its test writes for the packages.
     *
     * @return array<string, int>
     */
    private static function layers(): array
    {
        $tables = Tables::of('arch');
        $order = $tables['LAYERS'] ?? null;
        $placed = $tables['COMPONENTS'] ?? null;
        self::assertIsArray($order);
        self::assertContainsOnlyString($order);
        self::assertIsArray($placed);
        self::assertContainsOnlyString($placed);
        $order = array_flip($order);
        $layers = [];

        /** @var array<string, string> $placed */
        foreach ($placed as $component => $layer) {
            $layers[$component] = $order[$layer];
        }
        foreach (self::adapters() as $adapter => $component) {
            $layers[$adapter] = $layers[$component] ?? \PHP_INT_MAX;
        }

        return $layers;
    }

    /**
     * The component each runtime adapter implements, by the adapter.
     *
     * @return array<string, string>
     */
    private static function adapters(): array
    {
        $adapters = Tables::of('arch')['ADAPTERS'] ?? null;
        self::assertIsArray($adapters);

        /** @var array<string, string> $adapters */
        return $adapters;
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
        yield 'a name a programmer wrote, or nothing' => ['static fn(?string $name): int => 1;', false];
        yield 'a list under a name a programmer would write' => ['static fn(array $names): int => 1;', true];
        yield 'a header' => ['static fn(array $header): bool => true;', true];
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
     * A function that calls back keeps its own frame in a trace thrown from the callback, with
     * every argument it was handed, and an attribute cannot keep a built-in function's argument
     * out. So what is kept out of traces is not handed to one with a callback: neither a kept
     * parameter, nor a list whose items the callback keeps out. A `foreach` adds no frame.
     */
    #[DataProvider('packages')]
    public function testNoCallbackIsHandedWhatIsKeptOut(Package $package): void
    {
        $handed = [];
        foreach (self::sources($package) as $path => $parsed) {
            foreach (self::callbacksHandedWhatIsKeptOut($parsed) as $line => $function) {
                $handed[] = "{$path}:{$line} {$function}()";
            }
        }

        self::assertSame([], $handed, 'hand it over in a foreach');
    }

    /** @return iterable<string, array{string, list<int>}> */
    public static function callbacks(): iterable
    {
        $kept = '#[\SensitiveParameter]';
        yield 'a kept list filtered' => [
            "function f({$kept} array \$headers) { return array_filter(\$headers, fn(\$h) => 1); }",
            [1],
        ];
        yield 'a kept list sorted by a method' => [
            "function f({$kept} array \$headers) {\n usort(\$headers, self::order(...));\n}",
            [2],
        ];
        yield 'a callback that keeps its items out' => [
            "function f() { return array_map(static fn({$kept} array \$h) => 1, g()); }",
            [1],
        ];
        yield 'a kept list walked in a foreach' => [
            "function f({$kept} array \$headers) { foreach (\$headers as \$h) { g(\$h); } }",
            [],
        ];
        yield 'a kept list handed over without a callback' => [
            "function f({$kept} array \$headers) { return array_values(\$headers); }",
            [],
        ];
        yield 'a list that is not kept, filtered' => [
            "function f({$kept} string \$key, array \$names) { return array_filter(\$names, fn(\$n) => 1); }",
            [],
        ];
        yield 'a kept text handed to a callback the function is handed' => [
            "function f(callable \$each, {$kept} string \$text) {\n"
                . "return preg_replace_callback('/a/', \$each, \$text);\n}",
            [2],
        ];
        yield 'a kept text handed over beside a callable that is no parameter' => [
            "function f({$kept} string \$text) { return preg_replace_callback('/a/', \$each, \$text); }",
            [],
        ];
        yield 'a kept list a method is handed with a callback' => [
            "function f({$kept} array \$headers) { return \$this->each(\$headers, fn(\$h) => 1); }",
            [],
        ];
        yield 'a callback that keeps its items out, held in a local first' => [
            "function f(array \$names) {\n\$each = static fn({$kept} string \$n) => 1;\n"
                . "return array_any(\$names, \$each);\n}",
            [3],
        ];
        yield 'a callback held in a local that keeps nothing out' => [
            "function f(array \$names) {\n\$each = static fn(string \$n) => 1;\nreturn array_any(\$names, \$each);\n}",
            [],
        ];
        yield 'a list built from a kept one' => [
            "function f({$kept} array \$lines) {\nreturn array_any(array_column(\$lines, 0), fn(\$n) => 1);\n}",
            [2],
        ];
        yield 'a list unwrapped from where it was kept' => [
            "function f(\$stored) {\n\$lines = \$stored->getValue();\nreturn array_filter(\$lines, fn(\$n) => 1);\n}",
            [3],
        ];
        yield 'a callback that only captures what is kept' => [
            "function f({$kept} string \$wanted, array \$names) {\n"
                . "return array_any(\$names, fn(\$n) => \$n === \$wanted);\n}",
            [],
        ];
    }

    /**
     * The rule names what it should, by line, so that a call it passes is one that shows nothing kept.
     *
     * @param list<int> $lines
     */
    #[DataProvider('callbacks')]
    public function testACallbackHandedWhatIsKeptOutIsNamed(string $code, array $lines): void
    {
        $parsed = (new ParserFactory())->createForNewestSupportedVersion()->parse("<?php\n{$code}");
        self::assertIsArray($parsed);
        self::assertSame(
            $lines,
            array_map(static fn(int $line): int => $line - 1, array_keys(self::callbacksHandedWhatIsKeptOut($parsed))),
        );
    }

    /**
     * A coverage report counts no line an attribute stands on as one that runs. A closure or an
     * arrow function that spans lines and opens on the line of a parameter's attribute takes that
     * line, the first of the statement around it, out of the report, and the report may then name
     * the callback's last line as one no test reached.
     */
    #[DataProvider('packages')]
    public function testNoCallbackOpensOnTheLineOfAnAttribute(Package $package): void
    {
        $opened = [];
        foreach (self::sources($package) as $path => $parsed) {
            foreach (self::opensOnAnAttribute($parsed) as $line) {
                $opened[] = "{$path}:{$line}";
            }
        }

        self::assertSame([], $opened, 'put each parameter and its attribute on lines of their own');
    }

    /** @return iterable<string, array{string, list<int>}> */
    public static function openings(): iterable
    {
        $kept = '#[\SensitiveParameter]';
        yield 'an arrow function across lines' => [
            "\$f = static fn({$kept} string \$a): bool => \$a\n    === 'b';",
            [1],
        ];
        yield 'a closure across lines' => [
            "g(function ({$kept} string \$a): string {\n    return \$a;\n});",
            [1],
        ];
        yield 'the attribute of a later parameter' => [
            "g(static fn(int \$b, {$kept} string \$a): string\n    => \$a);",
            [1],
        ];
        yield 'one opening below another' => [
            "g(\n    static fn({$kept} string \$a): bool => \$a\n        === 'b',\n);",
            [2],
        ];
        yield 'the attribute on a line of its own' => [
            "g(function (\n    {$kept}\n    string \$a,\n): string {\n    return \$a;\n});",
            [],
        ];
        yield 'a callback on one line' => ["g(static fn({$kept} string \$a): string => \$a);", []];
        yield 'a callback across lines with no attribute' => [
            "g(function (string \$a): string {\n    return \$a;\n});",
            [],
        ];
    }

    /**
     * The rule names what it should, by line, so that a callback it passes is one a coverage report
     * reads whole.
     *
     * @param list<int> $lines
     */
    #[DataProvider('openings')]
    public function testACallbackOpeningOnTheLineOfAnAttributeIsNamed(string $code, array $lines): void
    {
        $parsed = (new ParserFactory())->createForNewestSupportedVersion()->parse("<?php\n{$code}");
        self::assertIsArray($parsed);
        self::assertSame(
            $lines,
            array_map(static fn(int $line): int => $line - 1, self::opensOnAnAttribute($parsed)),
        );
    }

    /**
     * The line of each closure and arrow function in `parsed` that spans lines and opens on the
     * line of one of its parameters' attributes.
     *
     * @param array<Node> $parsed
     *
     * @return list<int>
     */
    private static function opensOnAnAttribute(array $parsed): array
    {
        $lines = [];
        foreach ((new NodeFinder())->find($parsed, self::isClosure(...)) as $closure) {
            self::assertInstanceOf(FunctionLike::class, $closure);
            $line = $closure->getStartLine();
            $opens = $closure->getEndLine() !== $line && array_any(
                $closure->getParams(),
                static fn(Param $parameter): bool => array_any(
                    $parameter->attrGroups,
                    static fn(AttributeGroup $group): bool => $group->getStartLine() === $line,
                ),
            );
            if ($opens) {
                $lines[] = $line;
            }
        }

        return $lines;
    }

    /**
     * Each call in `parsed` of a function that is handed a callback and what is kept out: a
     * parameter its function keeps out, or a callback that keeps its own parameter out. A
     * callback is a function written in place, one named as `name(...)`, or a parameter of the
     * function that is a `callable` or a `Closure`, or a local such a callback was put in first.
     * What is handed is kept out where it is such a parameter, a local unwrapped from a
     * `SensitiveParameterValue`, or built from either, as `array_column($lines, 0)` is; what a
     * callback only captures is no argument of the call, and shows nowhere. By the call's line,
     * the function's name. A kept list copied to a variable by assignment alone is not seen.
     *
     * @param array<Node> $parsed
     * @return array<int, string>
     */
    private static function callbacksHandedWhatIsKeptOut(array $parsed): array
    {
        $finder = new NodeFinder();
        $found = [];
        foreach ($finder->findInstanceOf($parsed, FunctionLike::class) as $function) {
            $kept = [];
            $called = [];
            foreach ($function->getParams() as $parameter) {
                if (!$parameter->var instanceof Variable) {
                    continue;
                }
                if (self::isKept($parameter)) {
                    $kept[] = $parameter->var->name;
                }
                $type = $parameter->type instanceof NullableType ? $parameter->type->type : $parameter->type;
                if (($type instanceof Identifier || $type instanceof Name)
                    && \in_array($type->toString(), ['callable', 'Closure'], true)) {
                    $called[] = $parameter->var->name;
                }
            }
            $held = [];
            $own = self::ownNodes($function->getStmts() ?? []);
            foreach (array_filter($own, static fn(Node $node): bool => $node instanceof Assign) as $assigned) {
                if (!$assigned->var instanceof Variable || !\is_string($assigned->var->name)) {
                    continue;
                }
                if (self::isCallback($assigned->expr)) {
                    $held[$assigned->var->name] = $assigned->expr;
                }
                if ($assigned->expr instanceof MethodCall && $assigned->expr->name instanceof Identifier
                    && $assigned->expr->name->toString() === 'getValue') {
                    $kept[] = $assigned->var->name;
                }
            }
            foreach (array_filter($own, static fn(Node $node): bool => $node instanceof FuncCall) as $call) {
                if (!$call->name instanceof Name || $call->isFirstClassCallable()) {
                    continue;
                }
                $arguments = array_map(static fn(Arg $argument): Expr => $argument->value, $call->getArgs());
                $callbacks = array_map(
                    static fn(Expr $value): Expr => $value instanceof Variable && \is_string($value->name)
                        ? $held[$value->name] ?? $value
                        : $value,
                    array_filter(
                        $arguments,
                        static fn(Expr $value): bool => self::isCallback($value)
                            || ($value instanceof Variable && \is_string($value->name)
                                && (\in_array($value->name, $called, true) || isset($held[$value->name]))),
                    ),
                );
                $handed = array_any(
                    $arguments,
                    static fn(Expr $value): bool => !self::isCallback($value) && array_any(
                        [$value, ...$finder->findInstanceOf([$value], Variable::class)],
                        static fn(Expr $part): bool => $part instanceof Variable
                            && \in_array($part->name, $kept, true),
                    ),
                );
                $keeps = array_any(
                    $callbacks,
                    static fn(Expr $callback): bool => $callback instanceof FunctionLike
                        && array_any($callback->getParams(), self::isKept(...)),
                );
                if ($callbacks !== [] && ($handed || $keeps)) {
                    $found[$call->getStartLine()] = $call->name->toString();
                }
            }
        }
        ksort($found);

        return $found;
    }

    /**
     * Every node below `nodes` that is its function's own: what a function written inside it
     * holds is that function's, which is looked at on its own.
     *
     * @param array<Node> $nodes
     * @return list<Node>
     */
    private static function ownNodes(array $nodes): array
    {
        $collector = new class extends NodeVisitorAbstract {
            /** @var list<Node> */
            public array $own = [];

            #[Override]
            public function enterNode(Node $node): ?int
            {
                $this->own[] = $node;

                return $node instanceof FunctionLike ? NodeVisitor::DONT_TRAVERSE_CHILDREN : null;
            }
        };
        $traverser = new NodeTraverser($collector);
        $traverser->traverse($nodes);

        return $collector->own;
    }

    /** Whether `value` is a function written in place, or one named as `name(...)`. */
    private static function isCallback(Expr $value): bool
    {
        return self::isClosure($value) || ($value instanceof CallLike && $value->isFirstClassCallable());
    }

    /** Whether `parameter` carries `#[\SensitiveParameter]`. */
    private static function isKept(Param $parameter): bool
    {
        return array_any(
            $parameter->attrGroups,
            static fn(AttributeGroup $group): bool => array_any(
                $group->attrs,
                static fn(Attribute $attribute): bool => $attribute->name->toString() === SensitiveParameter::class,
            ),
        );
    }

    /**
     * Every file under the package's `src`, parsed, by its path from the package's directory.
     *
     * @return iterable<string, array<Node>>
     */
    private static function sources(Package $package): iterable
    {
        $parser = (new ParserFactory())->createForNewestSupportedVersion();
        $files = new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator("{$package->directory}/src", FilesystemIterator::SKIP_DOTS),
        );
        foreach ($files as $file) {
            self::assertInstanceOf(SplFileInfo::class, $file);
            $parsed = $parser->parse(Files::read($file->getPathname()));
            self::assertIsArray($parsed);
            yield substr($file->getPathname(), \strlen("{$package->directory}/")) => $parsed;
        }
    }

    /**
     * Every parameter of every closure and arrow function under the package's `src`, by its file,
     * line and name.
     *
     * @return iterable<string, Param>
     */
    private static function closureParameters(Package $package): iterable
    {
        foreach (self::sources($package) as $path => $parsed) {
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
        $kept = self::isKept($parameter);

        $type = $parameter->type instanceof NullableType ? $parameter->type->type : $parameter->type;
        $named = $type instanceof Identifier && $type->toString() === 'string'
            && \in_array($name, self::WRITTEN_BY_A_PROGRAMMER, true);

        return !$kept && !$named && self::writtenHoldsText($parameter->type);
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
     * A class that keeps what it holds out of `print_r` and `var_dump` with `__debugInfo` keeps it
     * out of the dumps that read past `__debugInfo` too: `var_export`, a cast to an array and
     * `serialize` read every property, and `json_encode` every public one. So no property of such a
     * class that can hold a text or a list holds it bare, unless `__debugInfo` shows it whole
     * anyway: it holds it in a `SensitiveParameterValue`, which each of them writes as nothing.
     * `dumped.txt` beside the tools names each property that holds no secret a caller handed in,
     * with why, and only shrinks: a line whose property is held out of reach is taken out.
     */
    #[DataProvider('packages')]
    public function testADumpShowsNothingDebugInfoKeepsOut(Package $package): void
    {
        $prefix = "packages/php/{$package->component}/";
        $found = [];
        foreach (self::sources($package) as $path => $parsed) {
            foreach (self::shownPastDebugInfo($parsed) as $shown) {
                $found[] = "{$prefix}{$path}:{$shown}";
            }
        }
        $listed = array_filter(
            array_keys(self::dumped()),
            static fn(string $label): bool => str_starts_with($label, $prefix),
        );
        self::assertSame(
            [],
            array_values(array_diff($found, $listed)),
            'hold it in a SensitiveParameterValue, or say in tools/dumped.txt why it holds no secret',
        );
        self::assertSame([], array_values(array_diff($listed, $found)), 'take its line out of tools/dumped.txt');
    }

    public function testEveryPropertyDumpedSaysWhy(): void
    {
        $unsaid = array_keys(array_filter(
            self::dumped(),
            static fn(string $why): bool => preg_match('/^\S+(?: \S+){3,}$/', $why) !== 1,
        ));
        self::assertSame([], $unsaid, 'say in four words or more why a dump may show it');
    }

    /** @return iterable<string, array{string, list<string>}> */
    public static function dumps(): iterable
    {
        $debug = 'public function __debugInfo(): array { return %s; }';
        $class = static fn(string $body, string $shown = '[]'): string => "final class A { {$body} "
            . \sprintf($debug, $shown) . ' }';
        yield 'a text held bare' => [$class('private string $x;'), ['A::$x']];
        yield 'a list handed to the constructor' => [
            $class('public function __construct(private array $x) {}'),
            ['A::$x'],
        ];
        yield 'a text or nothing' => [$class('public ?string $x;'), ['A::$x']];
        yield 'a text or a number' => [$class('private string|int $x;'), ['A::$x']];
        yield 'anything' => [$class('private $x;'), ['A::$x']];
        yield 'a text shown whole' => [$class('private string $x;', "['x' => \$this->x]"), []];
        yield 'a text shown by its length' => [$class('private string $x;', "['x' => \\strlen(\$this->x)]"), ['A::$x']];
        yield 'a text held out of reach' => [$class('private SensitiveParameterValue $x;'), []];
        yield 'a number' => [$class('private int $x;'), []];
        yield 'a constructor parameter that is no property' => [
            $class('public function __construct(string $x) {}'),
            [],
        ];
        yield 'a static text' => [$class('private static string $x = "";'), []];
        yield 'a text with nothing kept out of a dump' => ['final class A { private string $x; }', []];
    }

    /**
     * The rule names what it should, so that a class passing it is one whose dumps show nothing
     * its `__debugInfo` keeps out.
     *
     * @param list<string> $shown
     */
    #[DataProvider('dumps')]
    public function testAPropertyADumpShowsIsNamed(string $code, array $shown): void
    {
        $parsed = (new ParserFactory())->createForNewestSupportedVersion()->parse("<?php {$code}");
        self::assertIsArray($parsed);
        self::assertSame($shown, self::shownPastDebugInfo($parsed));
    }

    /**
     * Each property of a class with `__debugInfo` in `parsed` that can hold a text or a list,
     * holds it bare, and is not shown whole by `__debugInfo`, as `Class::$property`.
     *
     * @param array<Node> $parsed
     *
     * @return list<string>
     */
    private static function shownPastDebugInfo(array $parsed): array
    {
        $shown = [];
        foreach ((new NodeFinder())->findInstanceOf($parsed, Class_::class) as $class) {
            $debug = $class->getMethod('__debugInfo');
            if ($debug === null || $class->name === null) {
                continue;
            }
            $whole = [];
            foreach ((new NodeFinder())->findInstanceOf($debug->stmts ?? [], ArrayItem::class) as $item) {
                if (
                    $item->value instanceof PropertyFetch
                    && $item->value->var instanceof Variable
                    && $item->value->var->name === 'this'
                    && $item->value->name instanceof Identifier
                ) {
                    $whole[] = $item->value->name->toString();
                }
            }
            $properties = [];
            foreach ($class->getMethod('__construct')->params ?? [] as $parameter) {
                $named = $parameter->var instanceof Variable && \is_string($parameter->var->name);
                if ($parameter->flags !== 0 && $named) {
                    $properties[$parameter->var->name] = $parameter->type;
                }
            }
            foreach ($class->getProperties() as $property) {
                foreach ($property->isStatic() ? [] : $property->props as $one) {
                    $properties[$one->name->toString()] = $property->type;
                }
            }
            foreach ($properties as $name => $type) {
                if (self::writtenHoldsText($type) && !\in_array($name, $whole, true)) {
                    $shown[] = "{$class->name->toString()}::\${$name}";
                }
            }
        }

        return $shown;
    }

    /**
     * The properties `dumped.txt` names, each by its file and its class, with why a dump may show
     * it.
     *
     * @return array<string, string>
     */
    private static function dumped(): array
    {
        $dumped = [];
        foreach (explode("\n", Files::read(Files::repository(self::DUMPED))) as $line) {
            if ($line === '' || str_starts_with($line, '#')) {
                continue;
            }
            [$label, $why] = explode(' ', $line, 2) + [1 => ''];
            $dumped[$label] = $why;
        }

        return $dumped;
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
        $type = $parameter->getType();
        $named = $type instanceof ReflectionNamedType && $type->getName() === 'string'
            && \in_array($parameter->getName(), self::WRITTEN_BY_A_PROGRAMMER, true);

        return self::holdsText($type) && $parameter->getAttributes(SensitiveParameter::class) === [] && !$named;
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
