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
 * class is often named as another's, `read` or `parse`, and does another thing.
 *
 * A body below {@see self::FLOOR} tokens is passed over, since a one-line accessor is the same
 * wherever it is written and says nothing. Two functions of one file are passed over too: there
 * the second sits beside the first.
 *
 * `twice.txt` is a list of groups, each opened by comment lines that say why its copies are there,
 * and then one `file:name` a line; comment lines with no label after them say what the list is. A
 * pair of copies that no group holds fails, and so does a line whose function is no longer the copy
 * of another of its group, so the list only shrinks.
 */
final class TwiceTest extends TestCase
{
    /** The fewest tokens of a body, in its normal form, that are compared. */
    public const int FLOOR = 20;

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
            $functions = [...$functions, ...self::functions($label, $code)];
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
     * Every function and method with a body that a file holds, each with its label, its line and
     * its body in the normal form. A second function of one label in one file is `label#2`.
     *
     * @return list<array{label: string, file: string, name: string, line: int, body: list<string>}>
     */
    public static function functions(string $file, string $code): array
    {
        $parser = (new ParserFactory())->createForNewestSupportedVersion();
        $statements = $parser->parse($code) ?? [];
        $tokens = $parser->getTokens();
        $found = [];
        $places = ['free' => [], 'methods' => []];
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
            ];
        }
        $marks = [];
        foreach ($places as $kind => $byName) {
            $marks[$kind] = [];
            foreach ($byName as $name => $indices) {
                $bodies = array_map(static fn(int $index): array => $found[$index]['body'], $indices);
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
                'body' => self::resolved($function['body'], $marks['free'], $marks['methods']),
            ];
        }

        return $read;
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
     * callee's body.
     *
     * @param list<string> $body
     * @param array<string, string> $free
     * @param array<string, string> $methods
     * @return list<string>
     */
    private static function resolved(array $body, array $free, array $methods): array
    {
        foreach ($body as $at => $token) {
            if (($body[$at + 1] ?? '') !== '(') {
                continue;
            }
            $before = $body[$at - 1] ?? '';
            $owner = $body[$at - 2] ?? '';
            $name = strtolower($token);
            $mark = match (true) {
                $before === '::' && \in_array(strtolower($owner), ['self', 'static'], true),
                $before === '->' && $owner === '$this' => $methods[$name] ?? null,
                !\in_array($before, ['::', '->', '?->', 'function', 'new', 'fn'], true) => $free[$name] ?? null,
                default => null,
            };
            if ($mark !== null) {
                $body[$at] = "{$token}@{$mark}";
            }
        }

        return $body;
    }

    /**
     * Every set of functions in more than one file with one body of at least {@see self::FLOOR}
     * tokens, each set in the order of its labels, and the sets in the order of their first.
     *
     * @param list<array{label: string, file: string, name: string, line: int, body: list<string>}> $functions
     * @return list<list<array{label: string, file: string, name: string, line: int, body: list<string>}>>
     */
    public static function copies(array $functions): array
    {
        $byBody = [];
        foreach ($functions as $function) {
            if (\count($function['body']) >= self::FLOOR) {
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
     * @param list<list<array{label: string, file: string, name: string, line: int, body: list<string>}>> $copies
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
