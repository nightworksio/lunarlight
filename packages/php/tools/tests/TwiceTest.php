<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use FilesystemIterator;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Package;
use PhpParser\Node;
use PhpParser\Node\Stmt;
use PhpParser\NodeFinder;
use PhpParser\ParserFactory;
use PhpParser\Token;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RecursiveDirectoryIterator;
use RecursiveIteratorIterator;
use SplFileInfo;

/**
 * No function is written twice, as the arch rule over the Rust sources holds for the crates.
 *
 * A helper written again in a second package is a second place to mend and a second answer to
 * drift. So every function and every method with a body under each package's `src/` and `tests/`
 * is read with a PHP parser, its body is written in a normal form, and two in different files
 * whose normal forms are the same fail, unless `twice.txt` beside the tools holds them. A closure
 * is part of the body it is written in, and is not compared alone.
 *
 * The normal form is the body's tokens, without white space and comments, with each variable but
 * `$this` written as the place it is first seen, the parameters first in their order: a copy whose
 * variables are renamed is the same body. Every other name is kept, so is every literal, and
 * statements are read in their order. A call of a function or a method of the same file, through
 * its name, `self::`, `static::` or `$this->`, is written as the callee's body: a helper of one
 * class is often named as another's, `read` or `parse`, and does another thing. A constant of the
 * file, of a namespace or of a class, is written as its value where it is read by its name alone or
 * through `self::`, `static::` or its class's name, so that two files that each read a table of
 * their own the same way, `return self::WORDS[$reason]`, are not one body.
 *
 * A body below {@see self::FLOOR} tokens is passed over, since a one-line accessor, constructor or
 * fixture of a test is the same wherever it is written and says nothing. A helper is compared from
 * {@see self::HELPER_FLOOR}: one line of it is what another package would call, and a second copy
 * of it is a second place to mend. A helper is what PHP writes where TypeScript writes a function of
 * a file's own level: a function, or a static method that makes no instance of its class, under the
 * tooling's `src/`. The pure-PHP packages take a security fix and nothing else, so a copy found among
 * them could not be mended, and their helpers keep the floor of twenty. Two functions of one file
 * are passed over too: there the second sits beside the first.
 *
 * `twice.txt` is a list of groups, each opened by comment lines that say why its copies are there,
 * and then one `file:name` a line; comment lines with no label after them say what the list is. A
 * pair of copies that no group holds fails, and so does a line whose function is no longer the copy
 * of another of its group, so the list only shrinks.
 *
 * @phpstan-type Compared array{label: string, file: string, name: string, line: int, body: list<string>, helper: bool}
 */
final class TwiceTest extends TestCase
{
    /** The fewest tokens of a body, in its normal form, that are compared. */
    public const int FLOOR = 20;

    /** The fewest tokens of a helper's body that are compared. */
    public const int HELPER_FLOOR = 8;

    /** Where the helpers are that are compared from {@see self::HELPER_FLOOR}. */
    private const string HELPED = 'packages/php/tools/src/';

    /** The groups of copies known, each with why it is there. */
    private const string KNOWN = 'packages/php/tools/twice.txt';

    /** What is left out of a body's tokens: white space and comments. */
    private const array UNREAD = [T_WHITESPACE, T_COMMENT, T_DOC_COMMENT];

    public function testNoFunctionIsWrittenTwiceButThoseTheListHolds(): void
    {
        $known = self::known(Files::read(Files::repository(self::KNOWN)));
        self::assertSame([], $known['wrong'], 'write each group of twice.txt as its comment says');

        $functions = [];
        foreach (self::sources() as $label => $code) {
            $functions = [...$functions, ...self::functions($label, $code, str_starts_with($label, self::HELPED))];
        }

        self::assertSame([], self::compare(self::copies($functions), $known['groups']));
    }

    /** @return iterable<string, array{string, string, list<string>}> */
    public static function pairs(): iterable
    {
        $sum = 'function %s(array $items): int { $total = 0; foreach ($items as $item) { $total += $item * 2; } '
            . 'return $total; }';
        yield 'a copy with its variables renamed' => [
            sprintf($sum, 'first'),
            'function second(array $values): int { $sum = 0; foreach ($values as $value) { $sum += $value * 2; } '
                . 'return $sum; }',
            ['one.php:first ~ other.php:second'],
        ];
        yield 'the same body under another name' => [sprintf($sum, 'first'), sprintf($sum, 'second'), [
            'one.php:first ~ other.php:second',
        ]];
        yield 'the same statements in another order' => [
            'function first(array $a): array { $b = count($a); $c = array_sum($a); $d = max($a); '
                . 'return [$b, $c, $d]; }',
            'function second(array $a): array { $c = array_sum($a); $b = count($a); $d = max($a); '
                . 'return [$b, $c, $d]; }',
            [],
        ];
        yield 'another literal' => [sprintf($sum, 'first'), str_replace('* 2', '* 3', sprintf($sum, 'second')), []];
        yield 'one name, another body' => [
            sprintf($sum, 'first'),
            'function first(array $items): int { $total = 1; foreach ($items as $item) { $total *= $item + 2; } '
                . 'return $total; }',
            [],
        ];
        yield 'the parameters swapped' => [
            'function first(int $a, int $b): int { return intdiv($a, $b) + intdiv($a, 2) + intdiv($b, 3); }',
            'function second(int $a, int $b): int { return intdiv($b, $a) + intdiv($b, 2) + intdiv($a, 3); }',
            [],
        ];
        yield 'a one-liner under the floor' => [
            'final class A { private array $all = []; public function count(): int { return \count($this->all); } }',
            'final class B { private array $all = []; public function count(): int { return \count($this->all); } }',
            [],
        ];
        yield 'methods of two classes' => [
            "final class A { public function shown(array \$a): string { return implode(', ', array_map("
                . "static fn(string \$b): string => \"'{\$b}'\", \$a)); } }",
            "final class B { public function quoted(array \$x): string { return implode(', ', array_map("
                . "static fn(string \$y): string => \"'{\$y}'\", \$x)); } }",
            ['one.php:A::shown ~ other.php:B::quoted'],
        ];
        $reading = static fn(string $class, string $body): string => "final class {$class} { "
            . 'private static function read(string $a): array { return ' . $body . '; } '
            . 'public static function first(array $a): array { $b = self::read($a[0]); $c = self::read($a[1]); '
            . 'return [...$b, ...$c, \count($b)]; } }';
        yield 'helpers of their own, called alike' => [
            $reading('A', "explode(',', \$a)"),
            $reading('B', "str_split(\$a, 3)"),
            [],
        ];
        yield 'copies of one helper, called alike' => [
            $reading('A', "explode(',', \$a)"),
            $reading('B', "explode(',', \$a)"),
            ['one.php:A::first ~ other.php:B::first'],
        ];
    }

    /**
     * The check names a renamed copy and the same body under another name, and passes over what
     * only looks alike.
     *
     * @param list<string> $found
     */
    #[DataProvider('pairs')]
    public function testTwoFunctionsAreCopiesWhenTheirBodiesAreOneBody(string $one, string $other, array $found): void
    {
        $functions = [
            ...self::functions('one.php', "<?php\n{$one}\n"),
            ...self::functions('other.php', "<?php\n{$other}\n"),
        ];
        $pairs = array_map(
            static fn(array $set): string => implode(' ~ ', array_column($set, 'label')),
            self::copies($functions),
        );

        self::assertSame($found, $pairs);
    }

    /** @return iterable<string, array{string, bool, string, bool, bool}> */
    public static function helpers(): iterable
    {
        $filled = static fn(string $class, string $kind): string => "final class {$class} { {$kind} function "
            . 'fill(string $a): string { return random_bytes(\\strlen($a)); } }';
        $says = static fn(string $class, string $word): string => "final class {$class} { "
            . "private const array WORDS = ['a' => '{$word}']; "
            . 'public static function says(string $reason): string { return self::WORDS[$reason] . "."; } }';
        yield 'a helper of two packages, below the floor' => [
            $filled('A', 'public static'),
            true,
            $filled('B', 'private static'),
            true,
            true,
        ];
        yield 'a function of a file, below the floor' => [
            'function fill(string $a): string { return random_bytes(\\strlen($a)); }',
            true,
            $filled('B', 'public static'),
            true,
            true,
        ];
        yield 'a fixture of two tests, below the floor' => [
            $filled('A', 'public static'),
            false,
            $filled('B', 'public static'),
            false,
            false,
        ];
        yield 'a helper and a fixture, below the floor' => [
            $filled('A', 'public static'),
            true,
            $filled('B', 'public static'),
            false,
            false,
        ];
        yield 'a method of two classes, below the floor' => [
            $filled('A', 'public'),
            true,
            $filled('B', 'public'),
            true,
            false,
        ];
        yield 'a named constructor of two classes, below the floor' => [
            'final class A { public static function of(string $a): self { return new self(\\strlen($a)); } }',
            true,
            'final class B { public static function of(string $a): self { return new self(\\strlen($a)); } }',
            true,
            false,
        ];
        yield "each file's own table, read alike" => [$says('A', 'x'), true, $says('B', 'y'), true, false];
        yield 'one table in two files, read alike' => [$says('A', 'x'), true, $says('B', 'x'), true, true];
        yield "each file's own constant, read alike" => [
            "const WORD = 'x';\nfunction says(): string { return WORD . \".\" . WORD; }",
            true,
            "const WORD = 'y';\nfunction says(): string { return WORD . \".\" . WORD; }",
            true,
            false,
        ];
    }

    /** A short body is compared where it is a helper, and a constant of the file is read as its value. */
    #[DataProvider('helpers')]
    public function testAShortBodyIsComparedWhereItIsAHelper(
        string $one,
        bool $oneHelped,
        string $other,
        bool $otherHelped,
        bool $paired,
    ): void {
        $functions = [
            ...self::functions('one.php', "<?php\n{$one}\n", $oneHelped),
            ...self::functions('other.php', "<?php\n{$other}\n", $otherHelped),
        ];

        self::assertCount($paired ? 1 : 0, self::copies($functions));
    }

    public function testTwoFunctionsOfOneFileAreNotAPair(): void
    {
        $body = '{ $total = 0; foreach ($items as $item) { $total += $item * 2; } return $total; }';
        $code = "<?php\nfunction first(array \$items): int {$body}\nfunction second(array \$items): int {$body}\n";

        self::assertSame([], self::copies(self::functions('one.php', $code)));
    }

    public function testAFunctionIsNamedByItsClassAndASecondOfOneNameByItsPlace(): void
    {
        $code = "<?php\nnamespace A;\nfunction free() { return 1; }\nfinal class B { public function c() {} "
            . "abstract public function d(); }\ninterface E { public function f(); }\n"
            . "if (true) { function free() { return 2; } }\n\$g = new class { public function h() {} };\n";

        self::assertSame(
            ['f.php:free', 'f.php:B::c', 'f.php:free#2', 'f.php:class@anonymous::h'],
            array_column(self::functions('f.php', $code), 'label'),
        );
    }

    /** @return iterable<string, array{string, array<string, string>, list<string>}> */
    public static function lists(): iterable
    {
        yield 'groups with reasons' => [
            "# Q1: one.\n# More of it.\na.php:x\nb.php:y\n\n# Q2\nc.php:z\nd.php:w\n",
            ['Q1: one. More of it.' => 'a.php:x b.php:y', 'Q2' => 'c.php:z d.php:w'],
            [],
        ];
        yield 'nothing' => ['', [], []];
        yield 'comment lines alone' => ["# What the list is.\n\n", [], []];
        yield 'a group without a reason' => [
            "a.php:x\nb.php:y\n",
            [],
            ['line 1: a group of known copies says why they are there in a `#` line above it'],
        ];
        yield 'a group of one' => [
            "# Q1\na.php:x\n",
            [],
            ['line 1: a group of known copies names at least two functions'],
        ];
        yield 'a reason among the labels' => [
            "# Q1\na.php:x\n# more\nb.php:y\n",
            ['Q1' => 'a.php:x b.php:y'],
            ["line 3: a group's reason is written above its labels"],
        ];
    }

    /**
     * @param array<string, string> $groups
     * @param list<string> $wrong
     */
    #[DataProvider('lists')]
    public function testTheListIsReadAsGroupsEachWithItsReason(string $text, array $groups, array $wrong): void
    {
        $known = self::known($text);
        $read = [];
        foreach ($known['groups'] as $group) {
            $read[$group['reason']] = implode(' ', $group['labels']);
        }

        self::assertSame([$groups, $wrong], [$read, $known['wrong']]);
    }

    public function testAPairTheListDoesNotHoldFailsAndSoDoesALineThatIsNoCopyAnyMore(): void
    {
        $body = '{ $total = 0; foreach ($items as $item) { $total += $item * 2; } return $total; }';
        $function = static fn(string $name): string => "<?php\nfunction {$name}(array \$items): int {$body}\n";
        $functions = [
            ...self::functions('a.php', $function('x')),
            ...self::functions('b.php', $function('y')),
            ...self::functions('c.php', $function('z')),
        ];
        $copies = self::copies($functions);
        $known = static fn(string $text): array => self::known($text)['groups'];

        self::assertSame([], self::compare($copies, $known("# Q1\na.php:x\nb.php:y\nc.php:z\n")));
        self::assertSame(
            [
                'a.php:2: `x` is written again at c.php:2 as `z`; call one from the other, or move it to a package '
                    . 'at or below both (SPEC 2.2) and call it from each',
                'b.php:2: `y` is written again at c.php:2 as `z`; call one from the other, or move it to a package '
                    . 'at or below both (SPEC 2.2) and call it from each',
                'the known copy d.php:w is not the copy of another of its group any more; take its line out of the '
                    . 'list',
            ],
            self::compare($copies, $known("# Q1\na.php:x\nb.php:y\nd.php:w\n")),
        );
    }

    /**
     * Every file of every package's `src/` and `tests/`, by its path from the repository.
     *
     * @return iterable<string, string>
     */
    private static function sources(): iterable
    {
        foreach (Package::all() as $package) {
            foreach (['src', 'tests'] as $directory) {
                if (!is_dir("{$package->directory}/{$directory}")) {
                    continue;
                }
                $files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator(
                    "{$package->directory}/{$directory}",
                    FilesystemIterator::SKIP_DOTS,
                ));
                $repository = \dirname($package->directory, 3) . '/';
                foreach ($files as $file) {
                    self::assertInstanceOf(SplFileInfo::class, $file);
                    if ($file->getExtension() === 'php') {
                        yield substr($file->getPathname(), \strlen($repository)) => Files::read($file->getPathname());
                    }
                }
            }
        }
    }

    /**
     * Every function and method with a body that a file holds, each with its label, its line, its
     * body in the normal form and whether it is a helper, which it is only where `$helped` says
     * the file's helpers are compared. A second function of one label in one file is `label#2`.
     *
     * @return list<Compared>
     */
    public static function functions(string $file, string $code, bool $helped = false): array
    {
        $parser = (new ParserFactory())->createForNewestSupportedVersion();
        $statements = $parser->parse($code) ?? [];
        $tokens = $parser->getTokens();
        $found = [];
        $places = ['free' => [], 'methods' => [], 'members' => [], 'constants' => []];
        foreach ((new NodeFinder())->findInstanceOf($statements, Node\FunctionLike::class) as $node) {
            if (!($node instanceof Stmt\Function_ || $node instanceof Stmt\ClassMethod) || $node->stmts === null) {
                continue;
            }
            $simple = $node->name->toString();
            $method = $node instanceof Stmt\ClassMethod;
            $places[$method ? 'methods' : 'free'][strtolower($simple)][] = \count($found);
            $found[] = [
                'name' => $method ? self::owner($statements, $node) . "::{$simple}" : $simple,
                'line' => $node->getStartLine(),
                'body' => self::normal(self::parametersOf($node), self::bodyOf($tokens, $node)),
                'helper' => $helped && (!$method || self::isHelper($statements, $node)),
            ];
        }
        foreach ((new NodeFinder())->find($statements, self::declaresConstants(...)) as $declared) {
            \assert($declared instanceof Stmt\ClassConst || $declared instanceof Stmt\Const_);
            $kind = $declared instanceof Stmt\ClassConst ? 'members' : 'constants';
            foreach ($declared->consts as $constant) {
                $value = $constant->value;
                $places[$kind][$constant->name->toString()][] = self::normal([], array_values(\array_slice(
                    $tokens,
                    $value->getStartTokenPos(),
                    $value->getEndTokenPos() - $value->getStartTokenPos() + 1,
                )));
            }
        }
        $marks = [];
        foreach ($places as $kind => $byName) {
            $marks[$kind] = [];
            foreach ($byName as $name => $indices) {
                $bodies = array_map(
                    static fn(int|array $index): array => \is_int($index) ? $found[$index]['body'] : $index,
                    $indices,
                );
                $marks[$kind][$name] = substr(md5(serialize($bodies)), 0, 16);
            }
        }
        $seen = [];
        $read = [];
        foreach ($found as $function) {
            $count = $seen[$function['name']] = ($seen[$function['name']] ?? 0) + 1;
            $name = $count > 1 ? "{$function['name']}#{$count}" : $function['name'];
            $read[] = [
                'label' => "{$file}:{$name}",
                'file' => $file,
                'name' => $name,
                'line' => $function['line'],
                'body' => self::resolved($function['body'], $marks, self::classes($statements)),
                'helper' => $function['helper'],
            ];
        }

        return $read;
    }

    /** Whether a node declares constants, of a namespace or of a class. */
    private static function declaresConstants(Node $node): bool
    {
        return $node instanceof Stmt\ClassConst || $node instanceof Stmt\Const_;
    }

    /**
     * The names of the classes, interfaces, traits and enums a file declares, in lower case.
     *
     * @param array<Node> $statements
     * @return list<string>
     */
    private static function classes(array $statements): array
    {
        $names = [];
        foreach ((new NodeFinder())->findInstanceOf($statements, Stmt\ClassLike::class) as $class) {
            if ($class->name !== null) {
                $names[] = strtolower($class->name->toString());
            }
        }

        return $names;
    }

    /**
     * Whether a method is a helper: a static one that makes no instance of its own class, as a
     * named constructor does.
     *
     * @param array<Node> $statements
     */
    private static function isHelper(array $statements, Stmt\ClassMethod $method): bool
    {
        if (!$method->isStatic() || $method->isMagic()) {
            return false;
        }
        $returned = $method->returnType;
        $type = $returned instanceof Node\NullableType ? $returned->type : $returned;
        $name = $type instanceof Node\Name || $type instanceof Node\Identifier ? strtolower($type->toString()) : '';

        return !\in_array($name, ['self', 'static', strtolower(self::owner($statements, $method))], true);
    }

    /**
     * The names of a function's parameters, in their order.
     *
     * @return list<string>
     */
    private static function parametersOf(Stmt\Function_|Stmt\ClassMethod $node): array
    {
        $names = [];
        foreach ($node->params as $parameter) {
            if ($parameter->var instanceof Node\Expr\Variable && \is_string($parameter->var->name)) {
                $names[] = '$' . $parameter->var->name;
            }
        }

        return $names;
    }

    /**
     * The name of the class, interface, trait or enum a method is declared in.
     *
     * @param array<Node> $statements
     */
    private static function owner(array $statements, Stmt\ClassMethod $method): string
    {
        $owner = (new NodeFinder())->findFirst(
            $statements,
            static fn(Node $node): bool => $node instanceof Stmt\ClassLike
                && \in_array($method, $node->getMethods(), true),
        );
        \assert($owner instanceof Stmt\ClassLike);

        return $owner->name?->toString() ?? 'class@anonymous';
    }

    /**
     * The tokens of a function's body, from its `{` to its `}`: read back from the `}` that ends
     * it, since a `{` of an interpolated variable is closed by a `}` as a block is.
     *
     * @param array<Token> $tokens
     * @return list<Token>
     */
    private static function bodyOf(array $tokens, Stmt\Function_|Stmt\ClassMethod $node): array
    {
        $end = $node->getEndTokenPos();
        $depth = 0;
        for ($at = $end; $at >= $node->getStartTokenPos(); $at--) {
            $text = $tokens[$at]->text;
            $depth += match ($text) {
                '}' => 1,
                '{', '${' => -1,
                default => 0,
            };
            if ($depth === 0) {
                return array_values(\array_slice($tokens, $at, $end - $at + 1));
            }
        }

        return [];
    }

    /**
     * A body in its normal form: its tokens as text, but for white space and comments, and each
     * variable but `$this` as the place it was first seen, the parameters first.
     *
     * @param list<string> $parameters
     * @param list<Token> $tokens
     * @return list<string>
     */
    public static function normal(array $parameters, array $tokens): array
    {
        $places = [];
        foreach ($parameters as $parameter) {
            $places[$parameter] ??= \count($places);
        }
        $written = [];
        foreach ($tokens as $token) {
            if ($token->is(self::UNREAD)) {
                continue;
            }
            if ($token->is(T_VARIABLE) && $token->text !== '$this') {
                $places[$token->text] ??= \count($places);
                $written[] = '$' . $places[$token->text];
            } else {
                $written[] = $token->text;
            }
        }

        return $written;
    }

    /**
     * A body with each call of a function or a method of its own file written as the mark of the
     * callee's body, and each constant of the file read by its name, `self::`, `static::` or its
     * class's name as the mark of its value.
     *
     * @param list<string> $body
     * @param array<string, array<string, string>> $marks the marks of each kind, by name
     * @param list<string> $classes
     * @return list<string>
     */
    private static function resolved(array $body, array $marks, array $classes): array
    {
        foreach ($body as $at => $token) {
            $before = $body[$at - 1] ?? '';
            $owner = strtolower($body[$at - 2] ?? '');
            $own = $before === '::' && \in_array($owner, ['self', 'static', ...$classes], true);
            if (($body[$at + 1] ?? '') !== '(') {
                $mark = match (true) {
                    $own => $marks['members'][$token] ?? null,
                    !\in_array($before, ['::', '->', '?->'], true) => $marks['constants'][$token] ?? null,
                    default => null,
                };
            } else {
                $name = strtolower($token);
                $mark = match (true) {
                    $before === '::' && \in_array($owner, ['self', 'static'], true),
                    $before === '->' && $owner === '$this' => $marks['methods'][$name] ?? null,
                    !\in_array($before, ['::', '->', '?->', 'function', 'new', 'fn'], true)
                        => $marks['free'][$name] ?? null,
                    default => null,
                };
            }
            if ($mark !== null) {
                $body[$at] = "{$token}@{$mark}";
            }
        }

        return $body;
    }

    /**
     * Every set of functions in more than one file with one body of at least {@see self::FLOOR}
     * tokens, or {@see self::HELPER_FLOOR} of a helper, each set in the order of its labels, and the
     * sets in the order of their first.
     *
     * @param list<Compared> $functions
     * @return list<list<Compared>>
     */
    public static function copies(array $functions): array
    {
        $byBody = [];
        foreach ($functions as $function) {
            if (\count($function['body']) >= ($function['helper'] ? self::HELPER_FLOOR : self::FLOOR)) {
                $byBody[implode("\0", $function['body'])][] = $function;
            }
        }
        $sets = [];
        foreach ($byBody as $set) {
            if (\count(array_unique(array_column($set, 'file'))) > 1) {
                usort($set, static fn(array $a, array $b): int => strcmp($a['label'], $b['label']));
                $sets[] = $set;
            }
        }
        usort($sets, static fn(array $a, array $b): int => strcmp($a[0]['label'], $b[0]['label']));

        return $sets;
    }

    /**
     * The groups of the list of known copies, and a sentence for what in it is not a group.
     *
     * @return array{groups: list<array{reason: string, labels: list<string>}>, wrong: list<string>}
     */
    public static function known(string $text): array
    {
        $groups = [];
        $wrong = [];
        foreach (self::blocks($text) as [$first, $lines]) {
            $reason = [];
            $labels = [];
            foreach ($lines as $offset => $line) {
                if (!str_starts_with($line, '#')) {
                    $labels[] = $line;
                } elseif ($labels === []) {
                    $reason[] = trim(substr($line, 1));
                } else {
                    $wrong[] = 'line ' . ($first + $offset) . ": a group's reason is written above its labels";
                }
            }
            if ($labels === []) {
                // Comment lines alone say what the list is, and hold no group.
                continue;
            }
            if ($reason === []) {
                $wrong[] = "line {$first}: a group of known copies says why they are there in a `#` line above it";
            } elseif (\count($labels) < 2) {
                $wrong[] = "line {$first}: a group of known copies names at least two functions";
            } else {
                $groups[] = ['reason' => implode(' ', $reason), 'labels' => $labels];
            }
        }

        return ['groups' => $groups, 'wrong' => $wrong];
    }

    /**
     * The blocks of a text that blank lines part, each with the number of its first line and its
     * lines, trimmed.
     *
     * @return list<array{int, list<string>}>
     */
    private static function blocks(string $text): array
    {
        $blocks = [];
        $lines = [];
        $first = 1;
        foreach ([...explode("\n", $text), ''] as $index => $line) {
            $line = trim($line);
            if ($line !== '') {
                $first = $lines === [] ? $index + 1 : $first;
                $lines[] = $line;
            } elseif ($lines !== []) {
                $blocks[] = [$first, $lines];
                $lines = [];
            }
        }

        return $blocks;
    }

    /**
     * What the copies found and the known groups disagree on, a sentence each: a pair of copies in
     * two files that no group holds, and a label of a group whose function is the copy of no other
     * function of its group.
     *
     * @param list<list<Compared>> $copies
     * @param list<array{reason: string, labels: list<string>}> $known
     * @return list<string>
     */
    public static function compare(array $copies, array $known): array
    {
        $groupOf = [];
        foreach ($known as $index => $group) {
            foreach ($group['labels'] as $label) {
                $groupOf[$label] = $index;
            }
        }
        $sentences = [];
        $paired = [];
        foreach ($copies as $set) {
            foreach ($set as $first => $a) {
                foreach (\array_slice($set, $first + 1) as $b) {
                    if ($a['file'] === $b['file']) {
                        continue;
                    }
                    $held = isset($groupOf[$a['label']], $groupOf[$b['label']])
                        && $groupOf[$a['label']] === $groupOf[$b['label']];
                    if ($held) {
                        $paired[$a['label']] = true;
                        $paired[$b['label']] = true;
                    } else {
                        $sentences[] = "{$a['file']}:{$a['line']}: `{$a['name']}` is written again at "
                            . "{$b['file']}:{$b['line']} as `{$b['name']}`; call one from the other, or move it to "
                            . 'a package at or below both (SPEC 2.2) and call it from each';
                    }
                }
            }
        }
        foreach ($known as $group) {
            foreach ($group['labels'] as $label) {
                if (!isset($paired[$label])) {
                    $sentences[] = "the known copy {$label} is not the copy of another of its group any more; "
                        . 'take its line out of the list';
                }
            }
        }

        return $sentences;
    }
}
