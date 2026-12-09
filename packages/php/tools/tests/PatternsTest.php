<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use FilesystemIterator;
use Lunarlight\Tools\Files;
use PhpParser\Node;
use PhpParser\Node\Expr;
use PhpParser\Node\Name;
use PhpParser\Node\Scalar\String_;
use PhpParser\Node\Stmt;
use PhpParser\NodeFinder;
use PhpParser\NodeTraverser;
use PhpParser\NodeVisitor\NameResolver;
use PhpParser\ParserFactory;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RecursiveDirectoryIterator;
use RecursiveIteratorIterator;

/**
 * No pattern of a package gives up on a long text, or takes time that grows with its square.
 *
 * PCRE gives up on a text, and a `preg_*` function answers `false` or `null`, where a match takes
 * more than it allows: a frame of its JIT's stack for each time a group is repeated, so that a
 * group repeated over a stranger's text runs out of it after some thousands; or more steps than
 * `pcre.backtrack_limit` without its JIT. Read as no match, or cast to an empty text, that is
 * another answer than the Rust crate's. And a pattern that is not anchored is tried at every place
 * of a text: where it begins with a run, such as `[ \t]+`, and something after the run can still
 * fail, as `$` does before any other character, each try reads the run on from where it starts,
 * which PCRE without its JIT does, and a run of n characters is read n times over.
 *
 * So every pattern a package hands to a `preg_*` function or to `Lunarlight\Bytes\Pcre` is read
 * with a PHP parser, as far as it is written in the source: a literal, literals joined, a constant
 * of a class, or a variable set to those. Each is parsed here and refused where a group is
 * repeated without bound, or where one of its alternatives can begin with a run something after it
 * can fail: what can match nothing in front of a run, as `-?`, `\B` or a lookahead, is read past, as
 * a try reads past it at every place. A run held by `^` without the `m` flag, `\A` or `\G`, or by a
 * negative lookbehind of its own characters, such as `(?<![ \t])[ \t]+$`, is tried once, and passes;
 * `^` under `m` holds at every line, and another lookbehind can hold within the run. A pattern made
 * of what the source does not say, such as one a caller hands over, is not read.
 *
 * The parse knows what a pattern of these packages is made of, and no more: groups, lookarounds,
 * verbs, classes, escapes, alternatives and quantifiers, without the `x` flag.
 */
final class PatternsTest extends TestCase
{
    /** The functions that take a pattern first, PHP's own and the `bytes` package's. */
    private const array TAKING = [
        'preg_match', 'preg_match_all', 'preg_replace', 'preg_replace_callback', 'preg_split',
        'Lunarlight\Bytes\Pcre::replaced', 'Lunarlight\Bytes\Pcre::replacedBy', 'Lunarlight\Bytes\Pcre::pieces',
        'Lunarlight\Bytes\Pcre::at',
    ];

    /** A group repeated at most this often is held to a bound no text can push. */
    private const int MOST_REPEATED = 64;

    public function testNoPatternOfAPackageRepeatsAGroupOrReadsARunAgainFromEachOfItsCharacters(): void
    {
        $patterns = self::patterns();
        self::assertGreaterThan(200, \count($patterns));
        $refused = [];
        foreach ($patterns as [$place, $pattern]) {
            $why = self::refusal($pattern);
            if ($why !== null) {
                $refused[] = "{$place}: {$pattern}: {$why}";
            }
        }

        self::assertSame([], $refused);
    }

    /** @return iterable<string, array{string, ?string}> */
    public static function judged(): iterable
    {
        $repeated = 'a group is repeated without bound';
        $run = 'it is tried at every place, begins with a run, and can fail after it';
        yield 'a run before the end' => ['/[ \t]+$/', $run];
        yield 'a run at either end' => ['/^\p{White_Space}+|\p{White_Space}+$/uD', $run];
        yield 'a run before a sign' => ['~\s*#~', $run];
        yield 'a run in a group' => ['/(?:a|\d++)x/', $run];
        yield 'a run before a lookahead' => ['#[\]\\\\]+(?=x)#', $run];
        yield 'a run after what can be left out' => ['/-?[ \t]+$/', $run];
        yield 'a run after a group that can be left out' => ['/(?:ab|)[ \t]+$/', $run];
        yield 'a run after a boundary that holds within it' => ['/\B[ \t]+$/', $run];
        yield 'a run at a word boundary' => ['/\bx+$/', $run];
        yield 'a run after a lookahead' => ['/(?=[ \t])[ \t]+$/', $run];
        yield 'a run after a lookbehind its characters pass' => ['/(?<=[ \t])[ \t]+$/', $run];
        yield 'a run after a negative lookbehind of other characters' => ['/(?<!a)[ \t]+$/', $run];
        yield 'a run from the start of each line' => ['/^\s*#/m', $run];
        yield 'a run from the start of each line, by an option' => ['/(?m)^[ \t]*#/', $run];
        yield 'a repeated group' => ['/\A"(?:[^"\\\\]|\\\\.)*"\z/', $repeated];
        yield 'a possessive repeated group' => ['/\A(?:ab)*+\z/', $repeated];
        yield 'a group repeated past the bound' => ['/^(?:ab){1,65}$/D', $repeated];
        yield 'an atomic group repeated' => ['/^(?>a|b)+$/D', $repeated];
        yield 'an anchored run' => ['/^[ \t]+$/D', null];
        yield 'a run that begins after a lookbehind' => ['/^\h++|(?<!\h)\h++$/uD', null];
        yield 'a run with nothing after it' => ['/[A-Z]+/', null];
        yield 'a run after which nothing can fail' => ['/[^;]*;?/', null];
        yield 'a run from where the last match ended' => ['/\G[a-z]+=/', null];
        yield 'an anchored run after what can be left out' => ['/\A-?[ \t]+$/', null];
        yield 'a run after a negative lookbehind of its own characters' => ['/-?(?<![ \t])[ \t]+$/', null];
        yield 'a run after what never matches' => ['/(*FAIL)[ \t]+$/', null];
        yield 'a bounded run' => ['/={1,2}$/', null];
        yield 'a run the next try skips' => ['/(?:[a-z]++|[0-9])(*SKIP)(*FAIL)|[0-9]/', null];
        yield 'a group repeated within the bound' => ['/^(?:[0-9]{1,3}\.){3}[0-9]{1,3}$/D', null];
        yield 'verbs, a comment, an option and a class with a bracket' => [
            '/(?#note)(?i)[]a[:alpha:]]x(*SKIP)(*FAIL)|y\x{2028}\pL\p{Lu}/u',
            null,
        ];
        yield 'quoted signs' => ['/^\Q(a)*\E$/', null];
    }

    #[DataProvider('judged')]
    public function testAPatternIsJudgedByWhatPcreDoesWithIt(string $pattern, ?string $why): void
    {
        self::assertSame($why, self::refusal($pattern));
    }

    public function testAPatternIsFoundWhereverTheSourceSaysWhatItIs(): void
    {
        $code = <<<'PHP'
            <?php
            namespace Lunarlight\Fixture;
            use Lunarlight\Bytes\Pcre;
            final class Reads
            {
                private const string SPACE = '[ \t]';
                private const string RUN = '/' . self::SPACE . '+$/';
                public function read(string $text, bool $one): void
                {
                    preg_match('/^a$/', $text);
                    preg_replace(self::RUN, '', $text);
                    Pcre::pieces('/' . Other::WORD . '/', $text);
                    $pattern = $one ? '/b/' : '/c/';
                    preg_split($pattern, $text);
                    preg_match($text, $text);
                }
            }
            final class Other
            {
                public const string WORD = '[a-z]';
            }
            PHP;
        self::assertSame(
            [['f.php:10', '/^a$/'], ['f.php:11', '/[ \t]+$/'], ['f.php:12', '/[a-z]/'], ['f.php:14', '/b/'],
                ['f.php:14', '/c/']],
            self::found(['f.php' => $code]),
        );
    }

    /**
     * Every pattern the packages' sources say, as where it is handed over and the pattern.
     *
     * @return list<array{string, string}>
     */
    private static function patterns(): array
    {
        $repository = \dirname(__DIR__, 4) . '/';
        $codes = [];
        foreach (Files::matching("{$repository}packages/php/*/src") as $directory) {
            if (basename(\dirname($directory)) === 'tools') {
                continue;
            }
            $walk = new RecursiveIteratorIterator(
                new RecursiveDirectoryIterator($directory, FilesystemIterator::SKIP_DOTS),
            );
            foreach ($walk as $name => $file) {
                if (\is_string($name) && str_ends_with($name, '.php')) {
                    $codes[substr($name, \strlen($repository))] = Files::read($name);
                }
            }
        }

        return self::found($codes);
    }

    /**
     * The patterns of `codes`, each file's code by its name, that the source says.
     *
     * @param array<string, string> $codes
     *
     * @return list<array{string, string}>
     */
    private static function found(array $codes): array
    {
        $parser = new ParserFactory()->createForHostVersion();
        $finder = new NodeFinder();
        $files = [];
        $constants = [];
        foreach ($codes as $label => $code) {
            $traverser = new NodeTraverser(new NameResolver());
            $statements = $traverser->traverse($parser->parse($code) ?? []);
            $files[$label] = $statements;
            foreach ($finder->findInstanceOf($statements, Stmt\ClassLike::class) as $class) {
                foreach ($class->getConstants() as $declared) {
                    foreach ($declared->consts as $constant) {
                        $constants["{$class->namespacedName}::{$constant->name}"] = $constant->value;
                    }
                }
            }
        }
        $found = [];
        foreach ($files as $label => $statements) {
            foreach ($finder->findInstanceOf($statements, Stmt\ClassLike::class) as $class) {
                foreach ($finder->find($class->stmts, self::takes(...)) as $call) {
                    \assert($call instanceof Expr\FuncCall || $call instanceof Expr\StaticCall);
                    $argument = $call->getArgs()[0]->value ?? null;
                    $within = $finder->findFirst(
                        $class->getMethods(),
                        static fn(Node $node): bool => $node instanceof Stmt\ClassMethod
                            && $node->getStartLine() <= $call->getStartLine()
                            && $node->getEndLine() >= $call->getEndLine(),
                    );
                    $read = static fn(Expr $expression): ?array => self::value(
                        $expression,
                        (string) $class->namespacedName,
                        $constants,
                        $within instanceof Stmt\ClassMethod ? $within : null,
                    );
                    foreach ($argument === null ? [] : $read($argument) ?? [] as $pattern) {
                        $found[] = ["{$label}:{$call->getStartLine()}", $pattern];
                    }
                }
            }
        }

        return $found;
    }

    /** Whether `node` is a call that takes a pattern first. */
    private static function takes(Node $node): bool
    {
        $name = match (true) {
            $node instanceof Expr\FuncCall && $node->name instanceof Name => $node->name->toString(),
            $node instanceof Expr\StaticCall && $node->class instanceof Name && $node->name instanceof Node\Identifier
                => "{$node->class->toString()}::{$node->name}",
            default => '',
        };

        return \in_array($name, self::TAKING, true);
    }

    /**
     * Each text `expression` can be, as the source says it: null where it says no more than that
     * it is a text.
     *
     * @param array<string, Expr> $constants
     *
     * @return ?list<string>
     */
    private static function value(Expr $expression, string $class, array $constants, ?Stmt\ClassMethod $method): ?array
    {
        $read = static fn(Expr $part): ?array => self::value($part, $class, $constants, $method);
        if ($expression instanceof String_) {
            return [$expression->value];
        }
        if ($expression instanceof Expr\BinaryOp\Concat) {
            $left = $read($expression->left);
            $right = $read($expression->right);

            return $left === null || $right === null
                ? null
                : array_merge(...array_map(static fn(string $one): array => array_map(
                    static fn(string $other): string => $one . $other,
                    $right,
                ), $left));
        }
        if ($expression instanceof Expr\Ternary && $expression->if !== null) {
            $if = $read($expression->if);
            $else = $read($expression->else);

            return $if === null || $else === null ? null : [...$if, ...$else];
        }
        if ($expression instanceof Expr\ClassConstFetch && $expression->class instanceof Name
            && $expression->name instanceof Node\Identifier) {
            $owner = \in_array($expression->class->toLowerString(), ['self', 'static'], true)
                ? $class
                : $expression->class->toString();
            $declared = $constants["{$owner}::{$expression->name}"] ?? null;

            return $declared === null ? null : $read($declared);
        }
        if ($expression instanceof Expr\Variable && \is_string($expression->name) && $method !== null) {
            $assigned = new NodeFinder()->find(
                $method->stmts ?? [],
                static fn(Node $node): bool => $node instanceof Expr\Assign && $node->var instanceof Expr\Variable
                    && $node->var->name === $expression->name,
            );
            $values = array_map(
                static fn(Node $node): ?array => $node instanceof Expr\Assign ? $read($node->expr) : null,
                $assigned,
            );

            return $values === [] || \in_array(null, $values, true) ? null : array_merge(...$values);
        }

        return null;
    }

    /**
     * Why PCRE could give up on a long text with `pattern`, or take time that grows with its
     * square; null where it could not.
     */
    private static function refusal(string $pattern): ?string
    {
        $delimiter = $pattern[0];
        $end = strrpos($pattern, $delimiter);
        \assert($end !== false && $end > 0);
        $source = substr($pattern, 1, $end - 1);
        // `^` holds at the start of every line under the `m` flag, given after the pattern or within it.
        $lines = str_contains(substr($pattern, $end + 1), 'm') || preg_match('/\(\?[a-zA-Z]*m/', $source) === 1;
        $alternatives = new PcrePattern($source, $lines)->alternatives();
        if (self::repeats($alternatives)) {
            return 'a group is repeated without bound';
        }
        foreach ($alternatives as $alternative) {
            if (self::runFirst($alternative, [])) {
                return 'it is tried at every place, begins with a run, and can fail after it';
            }
        }

        return null;
    }

    /** @param list<list<PatternTerm>> $alternatives */
    private static function repeats(array $alternatives): bool
    {
        foreach ($alternatives as $alternative) {
            foreach ($alternative as $term) {
                $repeated = $term->kind === PatternTerm::GROUP && $term->max > self::MOST_REPEATED;
                if ($repeated || self::repeats($term->alternatives)) {
                    return true;
                }
            }
        }

        return false;
    }

    /**
     * Whether `alternative`, followed by `rest`, can begin with a run that something after it can
     * fail. What can match nothing in front of the run is read past, as a try reads past it at every
     * place: only an anchor, or a negative lookbehind of the run's own text, holds a run to one try.
     *
     * @param list<PatternTerm> $alternative
     * @param list<PatternTerm> $rest
     */
    private static function runFirst(array $alternative, array $rest): bool
    {
        $terms = [...$alternative, ...$rest];
        foreach ($terms as $at => $term) {
            $after = \array_slice($terms, $at + 1);
            if ($term->kind === PatternTerm::ANCHOR || self::holdsOnce($term, $after[0] ?? null)) {
                return false;
            }
            $run = $term->kind === PatternTerm::GROUP && $term->max === 1
                ? array_any($term->alternatives, static fn(array $inner): bool => self::runFirst($inner, $after))
                : self::isRun($term, $after);
            if ($run) {
                return true;
            }
            if (!self::empty($term)) {
                return false;
            }
        }

        return false;
    }

    /**
     * Whether `term` is a run that something in `after` can fail. `(*SKIP)` after the run tries the
     * pattern again where the run ended, and not within it.
     *
     * @param list<PatternTerm> $after
     */
    private static function isRun(PatternTerm $term, array $after): bool
    {
        return $term->max === PHP_INT_MAX
            && !array_any($after, static fn(PatternTerm $next): bool => $next->kind === PatternTerm::SKIP)
            && array_any($after, static fn(PatternTerm $next): bool => $next->min > 0);
    }

    /** Whether `term` is a negative lookbehind of the text of the run `next`, which fails within the run. */
    private static function holdsOnce(PatternTerm $term, ?PatternTerm $next): bool
    {
        return $term->kind === PatternTerm::BEHIND && $next?->max === PHP_INT_MAX && $next->text === $term->text;
    }

    /** Whether `term` can match no character. */
    private static function empty(PatternTerm $term): bool
    {
        return $term->min === 0
            || \in_array($term->kind, [PatternTerm::ASSERTION, PatternTerm::BEHIND, PatternTerm::SKIP], true)
            || ($term->kind === PatternTerm::GROUP && array_any(
                $term->alternatives,
                static fn(array $inner): bool => array_all($inner, self::empty(...)),
            ));
    }
}
