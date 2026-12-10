<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\Files;
use Lunarlight\Tools\Package;
use PhpParser\Node;
use PhpParser\Node\ArrayItem;
use PhpParser\Node\Expr\PropertyFetch;
use PhpParser\Node\Expr\Variable;
use PhpParser\Node\Identifier;
use PhpParser\Node\Stmt\Class_;
use PhpParser\NodeFinder;
use PhpParser\ParserFactory;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\DataProviderExternal;
use PHPUnit\Framework\TestCase;

/**
 * A class that keeps what it holds out of `print_r` and `var_dump` with `__debugInfo` keeps it
 * out of the dumps that read past `__debugInfo` too: `var_export`, a cast to an array and
 * `serialize` read every property, and `json_encode` every public one. So no property of such a
 * class that can hold a text or a list holds it bare, unless `__debugInfo` shows it whole anyway:
 * it holds it in a `SensitiveParameterValue`, which each of them writes as nothing.
 *
 * `dumped.txt` beside the tools names each property that holds no secret a caller handed in, with
 * why, and only shrinks: a line whose property is held out of reach is taken out.
 */
final class DumpedTest extends TestCase
{
    /** The properties a dump that reads past `__debugInfo` may show, each with why. */
    private const string DUMPED = 'packages/php/tools/dumped.txt';

    #[DataProviderExternal(PackagesTest::class, 'packages')]
    public function testADumpShowsNothingDebugInfoKeepsOut(Package $package): void
    {
        $prefix = "packages/php/{$package->component}/";
        $found = [];
        foreach (PackagesTest::sources($package) as $path => $parsed) {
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
                if (PackagesTest::writtenHoldsText($type) && !\in_array($name, $whole, true)) {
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
}
