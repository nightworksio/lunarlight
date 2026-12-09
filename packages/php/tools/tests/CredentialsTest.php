<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use FilesystemIterator;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Package;
use PhpParser\Node;
use PhpParser\Node\Expr\Throw_;
use PhpParser\Node\Name;
use PhpParser\Node\Stmt;
use PhpParser\NodeFinder;
use PhpParser\NodeTraverser;
use PhpParser\NodeVisitor\NameResolver;
use PhpParser\NodeVisitorAbstract;
use PhpParser\ParserFactory;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RecursiveDirectoryIterator;
use RecursiveIteratorIterator;
use SplFileInfo;

/**
 * Nothing a package holds can print a secret (AGENTS.md, rule 3), as its source says.
 *
 * Every class, interface, trait and enum under a package's `src/` is read with a PHP parser, and
 * each of its properties, a promoted parameter among them, is judged by its name and its type. A
 * property whose name holds the words of a line of the arch rule's list holds what it is named
 * for in a type that redacts it: the `secret` package's `Secret` or `SecretText`, or PHP's own
 * `SensitiveParameterValue`, which no dump, export, cast to an array or serialisation shows. A
 * class with such a property, or that uses a trait with one, says how it is shown and refuses to
 * be serialised, by methods of its own or of a trait it uses, as `Secret` itself does, so that
 * what it holds next to the credential is never written out with it.
 *
 * Two things tell apart a name that only sounds like a credential's:
 *
 * - its type cannot hold text a caller handed over: a number, a truth value, an enum, or a class
 *   of a package here, which is judged where it is declared, as a lexer's `Token` is;
 * - a container's type is what it holds, as a `list<Token>` says in its doc comment.
 *
 * A name whose credential's words are followed by a word of a line of the list that starts with
 * `-`, `name` or `type`, says what one is called or of what kind, as `secretName` and `tokenType`
 * do, and not what it is, and holds none: the list says so, and the Rust rule reads it alike.
 *
 * The Rust rule needs none of these, since a type there escapes it by writing its own `Debug`,
 * and a PHP object has every property dumped, exported and serialised unless it says otherwise.
 */
final class CredentialsTest extends TestCase
{
    /** The words that name a credential, which the arch rule over the Rust sources reads too. */
    private const string WORDS = 'crates/lunarlight-arch/credentials.txt';

    /** The types whose every showing is a redaction. */
    private const array REDACTING = [
        'Lunarlight\Secret\Secret', 'Lunarlight\Secret\SecretText', 'SensitiveParameterValue',
    ];

    /** The types, as PHP and its doc comments write them, that hold no text at all. */
    private const array TEXTLESS = [
        'bool', 'false', 'float', 'int', 'negative-int', 'never', 'non-negative-int', 'non-positive-int',
        'non-zero-int', 'null', 'positive-int', 'true', 'void',
    ];

    /** The types whose own words say nothing of what they hold, which is written within them. */
    private const array CONTAINERS = ['array', 'iterable', 'list', 'non-empty-array', 'non-empty-list'];

    /** The methods a class that holds a credential defines, and whether all each does is throw. */
    private const array REDACTS = ['__debugInfo' => false, '__serialize' => true, '__unserialize' => true];

    /** @var ?array{declared: list<string>, traits: array<string, array{node: Stmt\Trait_, holds: bool}>} */
    private static ?array $index = null;

    /** @return iterable<string, array{Package}> */
    public static function packages(): iterable
    {
        foreach (Package::all() as $package) {
            if ($package->component !== 'tools') {
                yield $package->component => [$package];
            }
        }
    }

    #[DataProvider('packages')]
    public function testNoPropertyNamedForACredentialHoldsItBare(Package $package): void
    {
        $bare = [];
        foreach (self::sources($package) as $label => $code) {
            $bare = [...$bare, ...self::judged($label, $code)['bare']];
        }

        self::assertSame([], $bare, 'hold it in a Secret or a SecretText');
    }

    #[DataProvider('packages')]
    public function testAClassThatHoldsACredentialSaysHowItIsShownAndIsNotSerialised(Package $package): void
    {
        $unredacted = [];
        foreach (self::sources($package) as $label => $code) {
            $unredacted = [...$unredacted, ...self::judged($label, $code)['unredacted']];
        }

        self::assertSame(
            [],
            $unredacted,
            'define __debugInfo, and __serialize and __unserialize that throw, as Secret does',
        );
    }

    /** @return iterable<string, array{string, list<string>}> */
    public static function names(): iterable
    {
        yield 'snake case' => ['api_key', ['api', 'key']];
        yield 'camel case' => ['apiKey', ['api', 'key']];
        yield 'an initialism' => ['APIKey', ['api', 'key']];
        yield 'an initialism alone' => ['TOKEN', ['token']];
        yield 'underscores all round' => ['__private__Key_', ['private', 'key']];
        yield 'a digit' => ['Sha256Digest', ['sha256', 'digest']];
        yield 'one word' => ['Apikey', ['apikey']];
        yield 'nothing' => ['', []];
    }

    /**
     * A name is cut into words as the arch rule cuts it, so the one list means the same in both.
     *
     * @param list<string> $words
     */
    #[DataProvider('names')]
    public function testANameIsReadAsItsWordsAsTheArchRuleReadsIt(string $name, array $words): void
    {
        self::assertSame($words, self::words($name));
    }

    /** @return iterable<string, array{string, bool}> */
    public static function credentials(): iterable
    {
        foreach (['ApiKey', 'APIKey', 'bearerToken', 'password', 'secret', 'signingKeys', 'refreshTokens'] as $name) {
            yield $name => [$name, true];
        }
        foreach (['key', 'keyId', 'tokenizer', 'secretary', 'publicKey', 'keyApi'] as $name) {
            yield $name => [$name, false];
        }
        yield 'a credential\'s name' => ['secretName', false];
        yield 'a credential\'s kind' => ['issuedTokenType', false];
        yield 'a credential after another\'s name' => ['secretNameToken', true];
    }

    #[DataProvider('credentials')]
    public function testANameIsACredentialsWhenItHoldsTheWordsOfALine(string $name, bool $credential): void
    {
        self::assertSame($credential, self::isCredential($name));
    }

    /** @return iterable<string, array{string, list<string>, list<string>}> */
    public static function sourcesJudged(): iterable
    {
        $class = static fn(string $body, string $more = ''): string => "<?php\nnamespace Lunarlight\\Fixture;\n"
            . "use Lunarlight\\Secret\\Secret;\nuse Lunarlight\\Secret\\SecretText;\n{$more}\n"
            . "final class Holder\n{\n{$body}\n}\n";
        $redacts = "public function __debugInfo(): array { return []; }\n"
            . "public function __serialize(): array { throw new \\LogicException('no'); }\n"
            . "public function __unserialize(array \$data): never { throw new \\LogicException('no'); }";
        yield 'text' => [$class('private string $token;'), ['f.php:8 Lunarlight\Fixture\Holder::$token'], []];
        yield 'no type' => [$class('private $password;'), ['f.php:8 Lunarlight\Fixture\Holder::$password'], []];
        yield 'a secret' => [$class("private Secret \$token;\n{$redacts}"), [], []];
        yield 'a secret text, or none' => [$class("private ?SecretText \$bearer;\n{$redacts}"), [], []];
        yield 'a promoted parameter' => [
            $class('public function __construct(private string $apiKey) {}'),
            ['f.php:8 Lunarlight\Fixture\Holder::$apiKey'],
            [],
        ];
        yield 'a parameter that is not a property' => [$class('public function __construct(string $token) {}'), [], []];
        yield 'a hidden value' => [
            $class("private \\SensitiveParameterValue \$secrets;\n{$redacts}"),
            [],
            [],
        ];
        yield 'a number' => [$class('private int $tokensRead;'), [], []];
        yield 'a class of a package' => [$class('private ?Token $token;', 'final class Token {}'), [], []];
        yield 'a list of them' => [
            $class("/** @var list<Token> */\nprivate array \$tokens;", 'final class Token {}'),
            [],
            [],
        ];
        yield 'a list of text' => [
            $class("/** @var list<int|string> taken */\nprivate array \$tokens;"),
            ['f.php:9 Lunarlight\Fixture\Holder::$tokens'],
            [],
        ];
        yield 'a list of text, promoted' => [
            $class("/** @param list<string> \$tokens what */\npublic function __construct(private array \$tokens) {}"),
            ['f.php:9 Lunarlight\Fixture\Holder::$tokens'],
            [],
        ];
        yield 'a list of secrets, promoted' => [
            $class("/** @param list<Secret> \$tokens */\npublic function __construct(private array \$tokens) {}\n"
                . $redacts),
            [],
            [],
        ];
        yield 'a shape that holds a secret' => [
            $class("/** @var array{name: string, token: Secret} */\nprivate array \$named;\n{$redacts}"),
            [],
            [],
        ];
        yield 'a shape whose keys are named for one' => [
            $class("/** @var array{token: int, 'secret': bool} */\nprivate array \$tokens;"),
            [],
            [],
        ];
        yield 'an array of anything' => [
            $class('private array $cookies;'),
            ['f.php:8 Lunarlight\Fixture\Holder::$cookies'],
            [],
        ];
        yield 'a class of another library' => [
            $class('private \DateTimeImmutable $token;'),
            ['f.php:8 Lunarlight\Fixture\Holder::$token'],
            [],
        ];
        yield 'the name of a secret' => [$class('public ?string $secretName;'), [], []];
        yield 'a trait' => [
            "<?php\nnamespace Lunarlight\\Fixture;\ntrait Held\n{\nprivate string \$secret;\n}\n",
            ['f.php:5 Lunarlight\Fixture\Held::$secret'],
            [],
        ];
        yield 'an anonymous class' => [
            "<?php\nnamespace Lunarlight\\Fixture;\nreturn new class {\nprivate string \$secret = '';\n};\n",
            ['f.php:4 class@anonymous::$secret'],
            [],
        ];
        yield 'a holder that says nothing' => [
            $class('private Secret $signingKey;'),
            [],
            [
                'f.php:6 Lunarlight\Fixture\Holder defines no __debugInfo',
                'f.php:6 Lunarlight\Fixture\Holder defines no __serialize',
                'f.php:6 Lunarlight\Fixture\Holder defines no __unserialize',
            ],
        ];
        yield 'a holder that serialises' => [
            $class("private Secret \$signingKey;\npublic function __debugInfo(): array { return []; }\n"
                . "public function __serialize(): array { return []; }\n"
                . "public function __unserialize(array \$data): void { \$x = 1; throw new \\LogicException('no'); }"),
            [],
            [
                'f.php:6 Lunarlight\Fixture\Holder::__serialize does not throw',
                'f.php:6 Lunarlight\Fixture\Holder::__unserialize does not throw',
            ],
        ];
        yield 'a holder by a doc comment' => [
            $class("/** @var array<string, SecretText> */\nprivate array \$tokens;"),
            [],
            [
                'f.php:6 Lunarlight\Fixture\Holder defines no __debugInfo',
                'f.php:6 Lunarlight\Fixture\Holder defines no __serialize',
                'f.php:6 Lunarlight\Fixture\Holder defines no __unserialize',
            ],
        ];
        yield 'a holder of a class that holds one' => [$class('private Token $held;', 'final class Token {}'), [], []];
        yield 'a secret under another name' => [$class('private Secret $held;'), [], []];
        $trait = "trait Holds\n{\nprivate Secret \$secret;\n{$redacts}\n}";
        yield 'a holder that takes what redacts it from a trait' => [
            $class("use Holds;\nprivate Secret \$token;", $trait),
            [],
            [],
        ];
        yield 'a holder by a trait' => [
            $class('use Holds;', "trait Holds\n{\nprivate Secret \$secret;\n}"),
            [],
            [
                'f.php:9 Lunarlight\Fixture\Holder defines no __debugInfo',
                'f.php:9 Lunarlight\Fixture\Holder defines no __serialize',
                'f.php:9 Lunarlight\Fixture\Holder defines no __unserialize',
            ],
        ];
    }

    /**
     * The rules refuse what they should, so that a package passing them is one that keeps them.
     *
     * @param list<string> $bare
     * @param list<string> $unredacted
     */
    #[DataProvider('sourcesJudged')]
    public function testASourceIsJudgedForWhatItHolds(string $code, array $bare, array $unredacted): void
    {
        self::assertSame(['bare' => $bare, 'unredacted' => $unredacted], self::judged('f.php', $code));
    }

    /**
     * The names the doc comment of a property, or of the constructor that promotes it, gives its
     * type, each class resolved: none where it gives none.
     *
     * @internal what the walk over a file asks, while the file's uses stand as they do there
     *
     * @return list<string>
     */
    public static function documented(Node $node, ?Stmt\ClassMethod $constructor, NameResolver $resolver): array
    {
        $type = null;
        if ($node instanceof Node\Param && $node->var instanceof Node\Expr\Variable && \is_string($node->var->name)) {
            $type = self::writtenType($node->getDocComment()?->getText() ?? '', null)
                ?? self::writtenType($constructor?->getDocComment()?->getText() ?? '', $node->var->name);
        } elseif ($node instanceof Stmt\Property) {
            $type = self::writtenType($node->getDocComment()?->getText() ?? '', null);
        }
        if ($type === null) {
            return [];
        }
        $type = (string) preg_replace(['/\'[^\']*\'|"[^"]*"/', '/[\w-]+\??\s*:(?!:)/'], '', $type);
        preg_match_all('/\\\\?[A-Za-z_][\w\\\\-]*/', $type, $found);

        return array_map(
            static fn(string $name): string => ctype_upper($name[0]) || str_contains($name, '\\')
                ? $resolver->getNameContext()->getResolvedClassName(new Name(ltrim($name, '\\')))->toString()
                : $name,
            $found[0],
        );
    }

    /**
     * The type a doc comment writes with `@var`, or with `@param` for `parameter`: up to the
     * first space outside its brackets, as phpstan reads it. Null where it writes none.
     */
    private static function writtenType(string $doc, ?string $parameter): ?string
    {
        $tag = $parameter === null ? 'var' : 'param';
        preg_match_all("/@(?:phpstan-|psalm-)?{$tag}\\s+/", $doc, $tags, PREG_OFFSET_CAPTURE);
        foreach ($tags[0] as [$written, $at]) {
            $start = $at + \strlen($written);
            $depth = 0;
            $end = $start;
            while ($end < \strlen($doc) && ($depth > 0 || !ctype_space($doc[$end]))) {
                $depth += match ($doc[$end]) {
                    '<', '{', '(', '[' => 1,
                    '>', '}', ')', ']' => -1,
                    default => 0,
                };
                ++$end;
            }
            $type = substr($doc, $start, $end - $start);
            $named = $parameter === null
                || preg_match('/\A\s+(?:\.\.\.)?\$' . preg_quote($parameter, '/') . '\b/', substr($doc, $end)) === 1;
            if ($named) {
                return $type;
            }
        }

        return null;
    }

    /**
     * Every file of a package's `src/`, by its path from the repository.
     *
     * @return iterable<string, string>
     */
    private static function sources(Package $package): iterable
    {
        $files = new RecursiveIteratorIterator(
            new RecursiveDirectoryIterator("{$package->directory}/src", FilesystemIterator::SKIP_DOTS),
        );
        $repository = \dirname($package->directory, 3) . '/';
        foreach ($files as $file) {
            self::assertInstanceOf(SplFileInfo::class, $file);
            if ($file->getExtension() === 'php') {
                yield substr($file->getPathname(), \strlen($repository)) => Files::read($file->getPathname());
            }
        }
    }

    /**
     * The statements of a file, its names resolved, and the names each property's doc comment
     * gives its type, by the property's node.
     *
     * @return array{list<Node>, array<int, list<string>>}
     */
    private static function parse(string $code): array
    {
        $resolver = new NameResolver();
        // A doc comment's names are resolved against the file's uses as they stand where it is
        // written, so they are read while the resolver walks the file.
        $reader = new class ($resolver) extends NodeVisitorAbstract {
            /** @var array<int, list<string>> */
            public array $documented = [];

            private ?Stmt\ClassMethod $constructor = null;

            public function __construct(private readonly NameResolver $resolver) {}

            public function enterNode(Node $node): null
            {
                if ($node instanceof Stmt\ClassMethod) {
                    $this->constructor = $node->name->toLowerString() === '__construct' ? $node : null;
                }
                if ($node instanceof Stmt\Property || $node instanceof Node\Param) {
                    $this->documented[spl_object_id($node)] = CredentialsTest::documented(
                        $node,
                        $this->constructor,
                        $this->resolver,
                    );
                }

                return null;
            }
        };
        $parsed = (new ParserFactory())->createForNewestSupportedVersion()->parse($code);
        self::assertNotNull($parsed);
        $traverser = new NodeTraverser($resolver, $reader);
        $statements = array_values($traverser->traverse($parsed));

        return [$statements, $reader->documented];
    }

    /**
     * What one file holds bare that is named for a credential, and each class in it that holds a
     * secret without redacting itself, each written as the place and what is there.
     *
     * @return array{bare: list<string>, unredacted: list<string>}
     */
    private static function judged(string $label, string $code): array
    {
        [$statements, $documented] = self::parse($code);
        $classes = (new NodeFinder())->findInstanceOf($statements, Stmt\ClassLike::class);
        $index = self::index();
        $declared = [...$index['declared'], ...array_values(array_map(self::nameOf(...), $classes))];
        $traits = $index['traits'];
        foreach ($classes as $class) {
            if ($class instanceof Stmt\Trait_) {
                $traits[self::nameOf($class)] = ['node' => $class, 'holds' => self::holds($class, $documented)];
            }
        }
        $bare = [];
        $unredacted = [];
        foreach ($classes as $class) {
            $name = self::nameOf($class);
            foreach (self::credentialsOf($class, $documented) as $property) {
                if (!$property['redacted'] && self::mayHoldText($property['kept'], $declared)) {
                    $bare[] = "{$label}:{$property['line']} {$name}::\${$property['name']}";
                }
            }
            if (!$class instanceof Stmt\Class_) {
                continue;
            }
            $used = [];
            foreach ($class->getTraitUses() as $use) {
                foreach ($use->traits as $trait) {
                    $used[] = $traits[$trait->toString()] ?? null;
                }
            }
            $used = array_values(array_filter($used));
            if (self::holds($class, $documented) || array_any($used, static fn(array $one): bool => $one['holds'])) {
                $where = "{$label}:{$class->getStartLine()} {$name}";
                $unredacted = [...$unredacted, ...self::unredacted($class, array_column($used, 'node'), $where)];
            }
        }

        return ['bare' => $bare, 'unredacted' => $unredacted];
    }

    /**
     * Each property of `class` named for a credential: its name and its line, the names its type
     * is judged by, its doc comment's where it gives one, and whether that type redacts.
     *
     * @param array<int, list<string>> $documented
     *
     * @return list<array{name: string, line: int, kept: list<string>, redacted: bool}>
     */
    private static function credentialsOf(Stmt\ClassLike $class, array $documented): array
    {
        $found = [];
        foreach (self::propertiesOf($class) as $property) {
            if (!self::isCredential($property['name'])) {
                continue;
            }
            $native = self::named($property['type']);
            $written = $documented[spl_object_id($property['node'])] ?? [];
            $found[] = [
                'name' => $property['name'],
                'line' => $property['line'],
                'kept' => $written !== [] ? $written : $native,
                'redacted' => array_intersect([...$native, ...$written], self::REDACTING) !== [],
            ];
        }

        return $found;
    }

    /**
     * Whether `class` holds a credential itself: a property named for one, in a type that redacts.
     *
     * @param array<int, list<string>> $documented
     */
    private static function holds(Stmt\ClassLike $class, array $documented): bool
    {
        return array_any(
            self::credentialsOf($class, $documented),
            static fn(array $property): bool => $property['redacted'],
        );
    }

    private static function nameOf(Stmt\ClassLike $class): string
    {
        return $class->namespacedName?->toString() ?? 'class@anonymous';
    }

    /**
     * Each property of `class`, a promoted parameter of its constructor among them: its name, its
     * line, its declared type, and the node its doc comment is read from.
     *
     * @return list<array{name: string, line: int, type: ?Node, node: Node}>
     */
    private static function propertiesOf(Stmt\ClassLike $class): array
    {
        $found = [];
        foreach ($class->getProperties() as $property) {
            foreach ($property->props as $one) {
                $found[] = [
                    'name' => $one->name->toString(),
                    'line' => $one->getStartLine(),
                    'type' => $property->type,
                    'node' => $property,
                ];
            }
        }
        foreach ($class->getMethod('__construct')->params ?? [] as $param) {
            if ($param->isPromoted() && $param->var instanceof Node\Expr\Variable && \is_string($param->var->name)) {
                $found[] = [
                    'name' => $param->var->name,
                    'line' => $param->getStartLine(),
                    'type' => $param->type,
                    'node' => $param,
                ];
            }
        }

        return $found;
    }

    /**
     * The names a declared type is made of: a class by its whole name, and PHP's own types in
     * lower case. None where no type is declared.
     *
     * @return list<string>
     */
    private static function named(?Node $type): array
    {
        return match (true) {
            $type instanceof Node\Identifier => [$type->toLowerString()],
            $type instanceof Name => [$type->toString()],
            $type instanceof Node\NullableType => [...self::named($type->type), 'null'],
            $type instanceof Node\UnionType, $type instanceof Node\IntersectionType => array_merge(
                ...array_map(self::named(...), $type->types),
            ),
            default => [],
        };
    }

    /**
     * Whether a type made of `names` may hold text a caller handed over: it says nothing of what
     * it holds beyond a container or null, or one of its other names is neither a type that holds
     * no text nor a class of a package here, `declared`, which is judged where it is declared.
     *
     * @param list<string> $names
     * @param list<string> $declared
     */
    private static function mayHoldText(array $names, array $declared): bool
    {
        $held = array_diff($names, self::CONTAINERS, ['null']);

        return $held === [] || array_diff($held, self::TEXTLESS, $declared, ['self', 'static']) !== [];
    }

    /**
     * What `class`, which holds a credential, lacks of what redacts it, each written after
     * `where`: a method of its own, or of a trait it uses.
     *
     * @param list<Stmt\Trait_> $traits
     *
     * @return list<string>
     */
    private static function unredacted(Stmt\Class_ $class, array $traits, string $where): array
    {
        $lacks = [];
        foreach (self::REDACTS as $method => $throws) {
            $defined = $class->getMethod($method);
            foreach ($traits as $trait) {
                $defined ??= $trait->getMethod($method);
            }
            if ($defined === null) {
                $lacks[] = "{$where} defines no {$method}";
            } elseif ($throws && !self::onlyThrows($defined)) {
                $lacks[] = "{$where}::{$method} does not throw";
            }
        }

        return $lacks;
    }

    /** Whether all a method does is throw. */
    private static function onlyThrows(Stmt\ClassMethod $method): bool
    {
        $body = $method->stmts ?? [];

        return \count($body) === 1 && $body[0] instanceof Stmt\Expression && $body[0]->expr instanceof Throw_;
    }

    /**
     * Every class, interface, trait and enum the packages declare, by its whole name, and each
     * trait, with whether it holds a credential itself.
     *
     * @return array{declared: list<string>, traits: array<string, array{node: Stmt\Trait_, holds: bool}>}
     */
    private static function index(): array
    {
        if (self::$index === null) {
            $index = ['declared' => [], 'traits' => []];
            foreach (self::packages() as [$package]) {
                foreach (self::sources($package) as $code) {
                    [$statements, $documented] = self::parse($code);
                    foreach ((new NodeFinder())->findInstanceOf($statements, Stmt\ClassLike::class) as $class) {
                        $index['declared'][] = self::nameOf($class);
                        if ($class instanceof Stmt\Trait_) {
                            $index['traits'][self::nameOf($class)] = [
                                'node' => $class,
                                'holds' => self::holds($class, $documented),
                            ];
                        }
                    }
                }
            }
            self::$index = $index;
        }

        return self::$index;
    }

    /**
     * Whether `name` may hold a credential: its words hold the words of a line of the list, in a
     * row, and no word after them makes it say what the credential is called or of what kind.
     */
    private static function isCredential(string $name): bool
    {
        $words = self::words($name);
        foreach (self::entries() as $entry) {
            foreach (array_keys($words) as $at) {
                $named = \array_slice($words, $at, \count($entry)) === $entry
                    && !\in_array($words[$at + \count($entry)] ?? null, self::about(), true);
                if ($named) {
                    return true;
                }
            }
        }

        return false;
    }

    /**
     * The lines of the list of words, each as its words, but for a comment, a blank line and a
     * line that starts with `-`, which {@see about()} reads.
     *
     * @return list<list<string>>
     */
    private static function entries(): array
    {
        $entries = [];
        foreach (explode("\n", Files::read(Files::repository(self::WORDS))) as $line) {
            $words = preg_split('/\s+/', trim($line), flags: PREG_SPLIT_NO_EMPTY);
            if ($words !== false && $words !== [] && !\in_array($words[0][0], ['#', '-'], true)) {
                $entries[] = $words;
            }
        }
        self::assertNotSame([], $entries);

        return $entries;
    }

    /**
     * The words of the list that, straight after a line's words, make a name say what a
     * credential is called or of what kind: each line that starts with `-`, without it.
     *
     * @return list<string>
     */
    private static function about(): array
    {
        $about = [];
        foreach (explode("\n", Files::read(Files::repository(self::WORDS))) as $line) {
            $word = trim($line);
            if (str_starts_with($word, '-') && trim(substr($word, 1)) !== '') {
                $about[] = trim(substr($word, 1));
            }
        }

        return $about;
    }

    public function testTheWordsAfterACredentialsAreReadFromTheList(): void
    {
        self::assertSame(['name', 'type'], self::about());
    }

    /**
     * The words of a name, in lower case, as the arch rule cuts it: at each `_`, and where a
     * capital starts after a small letter or a digit, or before a small letter after a capital.
     *
     * @return list<string>
     */
    private static function words(string $name): array
    {
        $letters = str_split($name);
        $words = [''];
        foreach ($letters as $at => $letter) {
            $before = $letters[$at - 1] ?? '';
            $after = $letters[$at + 1] ?? '';
            $starts = ctype_upper($letter) && (
                ctype_lower($before) || ctype_digit($before) || (ctype_upper($before) && ctype_lower($after))
            );
            if ($letter === '_' || $starts) {
                $words[] = '';
            }
            if ($letter !== '_') {
                $words[\count($words) - 1] .= strtolower($letter);
            }
        }

        return array_values(array_filter($words, static fn(string $word): bool => $word !== ''));
    }
}
