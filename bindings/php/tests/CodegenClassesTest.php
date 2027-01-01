<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Error;
use LogicException;
use Lunarlight\Codegen\Collided;
use Lunarlight\Codegen\Collision;
use Lunarlight\Codegen\File;
use Lunarlight\Codegen\Generator;
use Lunarlight\Codegen\Indent;
use Lunarlight\Codegen\Language;
use Lunarlight\Codegen\Model;
use Lunarlight\Codegen\Named;
use Lunarlight\Codegen\Opened;
use Lunarlight\Codegen\Place;
use Lunarlight\Codegen\Quote;
use Lunarlight\Codegen\Scope;
use Lunarlight\Codegen\Shown;
use Lunarlight\Codegen\Style;
use Lunarlight\Codegen\Unnamed;
use Lunarlight\Codegen\Unread;
use Lunarlight\Codegen\Writer;
use Lunarlight\Named\Casing;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Codegen\`, for what the vectors do not ask: the crate's tables, a
 * writer's calls chained and its depth, an indent and a style made and changed, a scope changed
 * and what it refuses a name with, a generator's
 * documents and grammar, what a file not read back holds and explains, a model's documents and
 * the keys of its names, what is refused before the crate is asked, and that only the extension
 * makes a file, an indent, what is opened or a refusal.
 */
final class CodegenClassesTest extends TestCase
{
    /** A schema of a default, of a field left out or null, and of a tagged union. */
    private const string DEFAULTED = '{"type": "object", "properties": {"a": {"type": "integer", "default": 3}, '
        . '"b": {"type": ["string", "null"]}, "shape": {"oneOf": [{"type": "object", '
        . '"properties": {"kind": {"const": "dot"}, "at": {"type": "integer"}}, "required": ["kind", "at"]}]}}}';

    /** A schema of secrets, one by its name, in a list and in a type that is one whole. */
    private const string SECRET = '{"$defs": {"Key": {"type": "string", "x-secret": true}, '
        . '"Login": {"type": "object", "x-secret": true, '
        . '"properties": {"user": {"type": "string"}}, "required": ["user"]}, '
        . '"Account": {"type": "object", "properties": {"name": {"type": "string"}, "key": {"$ref": "#/$defs/Key"}, '
        . '"keys": {"type": "array", "items": {"type": "string", "x-secret": true}}, '
        . '"login": {"$ref": "#/$defs/Login"}}, '
        . '"required": ["name"]}}}';

    /** A schema of one named type, which every language writes a file of its own for. */
    private const string PET = '{"$defs": {"Pet": {"type": "object", "properties": {"name": {"type": "string"}}}}}';

    /** A document whose own type is an object, which every language writes a file of its own for. */
    private const string OBJECT = '{"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"]}';

    /** A schema whose two types are one name in PHP, as are two fields of the first. */
    private const string ALIKE = <<<'JSON'
        {"$defs": {
            "a-b": {"type": "object", "properties": {"c-d": {}, "c_d": {}}},
            "a_b": {"type": "object", "properties": {"e": {}}}
        }}
        JSON;

    /**
     * The paths of the files a grammar was handed, in the order it was handed them.
     *
     * @var list<string>
     */
    private array $handed = [];

    public function testTheTablesAreTheCrates(): void
    {
        $tables = Tables::of('codegen');

        self::assertSame($tables['LANGUAGES'], self::sorted(array_map(
            static fn(Language $language): string => $language->value,
            Language::cases(),
        )));
        self::assertSame(Tables::of('named')['CASINGS'] ?? null, self::sorted(array_map(
            static fn(Casing $casing): string => $casing->value,
            Casing::cases(),
        )));
        self::assertSame($tables['PLACES'], self::sorted(array_map(
            static fn(Place $place): string => $place->value,
            Place::cases(),
        )));
        $indents = [];
        foreach (Language::cases() as $language) {
            $indents[$language->value] = $language->indent()->spaces ?? 'tab';
        }
        ksort($indents, SORT_STRING);
        self::assertSame($tables['INDENTS'], $indents);
    }

    public function testTheWordsEachLanguageKeepsAreTheCrates(): void
    {
        $kept = [];
        foreach (Language::cases() as $language) {
            $words = [];
            foreach (Place::cases() as $place) {
                $words[$place->value] = $language->reserved($place);
            }
            ksort($words, SORT_STRING);
            $kept[$language->value] = $words;
        }
        ksort($kept, SORT_STRING);

        self::assertSame(Tables::of('codegen')['RESERVED'], $kept);
    }

    public function testWhatAScopeHoldsAndWhereItFoldsCaseAreTheCrates(): void
    {
        $languages = self::sorted(array_map(static fn(Language $one): string => $one->value, Language::cases()));
        $places = self::sorted(array_map(static fn(Place $one): string => $one->value, Place::cases()));
        $folded = [];
        foreach ($languages as $language) {
            foreach ($places as $place) {
                if (new Scope(Language::from($language), Place::from($place))->folds) {
                    $folded[] = [$language, $place];
                }
                self::assertTrue(Scope::folded(Language::from($language), Place::from($place))->folds);
            }
        }

        self::assertSame(
            ['FOLDED' => $folded, 'LENGTH' => Scope::LENGTH, 'NAMES' => Scope::NAMES],
            Tables::of('codegen')['SCOPE'],
        );
    }

    public function testAScopeChangedIsANewOneThatHoldsTheNamesItHad(): void
    {
        $scope = new Scope(Language::Python, Place::Member);
        $scope->reported('list', Casing::Snake, 'list');
        $keeping = $scope->keeping(['dict']);
        $bounded = $keeping->bounded(1, 5);

        self::assertNotSame($scope, $keeping);
        self::assertNotSame($keeping, $bounded);
        // The first keeps nothing and has its own bounds, whatever was asked of the others.
        self::assertSame('dict', $scope->numbered('dict', Casing::Snake, 'dict')->name);
        self::assertSame('dict_', $keeping->numbered('dict', Casing::Snake, 'dict')->name);
        self::assertSame('a_long_name', $keeping->numbered('a_long_name', Casing::Snake, 'a long name')->name);
        // Each holds the name the first had when it was made.
        self::assertSame('list_2', $keeping->numbered('list', Casing::Snake, 'List')->name);
        $full = self::thrown(static fn(): Named => $bounded->numbered('other', Casing::Snake, 'other'));
        self::assertInstanceOf(Unnamed::class, $full);
        self::assertSame(['full', 1], [$full->kind(), $full->most]);
    }

    public function testATextReportedIsCasedAndAnswersItsName(): void
    {
        $scope = new Scope(Language::Rust, Place::Member);
        $named = $scope->reported('user-id', Casing::Snake, 'user-id');

        // A name that is reported yielded to none.
        self::assertSame(['name' => 'user_id', 'wanted' => null, 'first' => null], get_object_vars($named));
        self::assertSame('UserId', $scope->reported('user id', Casing::Pascal, 'user id')->name);
    }

    /** @return array<string, array{Language, Place, Casing, string}> */
    public static function keyed(): array
    {
        return [
            'a function of Rust' => [Language::Rust, Place::Function, Casing::Snake, 'a_b'],
            'a variable of Rust' => [Language::Rust, Place::Variable, Casing::Snake, 'a_b'],
            'a constant of PHP' => [Language::Php, Place::Member, Casing::ScreamingSnake, 'A_B'],
        ];
    }

    #[DataProvider('keyed')]
    public function testTwoSpellingsOfOneKeyClashWhereAKeyIsNamed(
        Language $language,
        Place $place,
        Casing $casing,
        string $name,
    ): void {
        $scope = new Scope($language, $place);
        self::assertSame($name, $scope->reported('a.b', $casing, 'a.b')->name);
        $refused = self::thrown(static fn(): Named => $scope->reported('a_b', $casing, 'a_b'));

        self::assertInstanceOf(Unnamed::class, $refused);
        self::assertSame(['taken', $name, 'a.b', 'a_b'], [
            $refused->kind(),
            $refused->name,
            $refused->first,
            $refused->source,
        ]);
    }

    public function testACallThatIsRefusedLeavesTheScopeAsItWas(): void
    {
        $scope = new Scope(Language::Php, Place::Member)->bounded(2, 5);
        $scope->reported('a.b', Casing::ScreamingSnake, 'a.b');
        $kinds = [];
        foreach (['...', '2.b', 'class', 'a.b.c.d', 'a_b'] as $text) {
            $refused = self::thrown(static fn(): Named => $scope->reported($text, Casing::ScreamingSnake, $text));
            self::assertInstanceOf(Unnamed::class, $refused);
            $kinds[] = $refused->kind();
        }

        self::assertSame(['empty', 'malformed', 'reserved', 'long', 'taken'], $kinds);
        // The first still has its name, and there is room for one more and no more.
        $again = self::thrown(static fn(): Named => $scope->reported('A B', Casing::ScreamingSnake, 'again'));
        self::assertInstanceOf(Unnamed::class, $again);
        self::assertSame('a.b', $again->first);
        self::assertSame('C_D', $scope->reported('c.d', Casing::ScreamingSnake, 'c.d')->name);
        $full = self::thrown(static fn(): Named => $scope->reported('e', Casing::ScreamingSnake, 'e'));
        self::assertInstanceOf(Unnamed::class, $full);
        self::assertSame(['full', 2], [$full->kind(), $full->most]);
    }

    /** @return array<string, array{Closure(Scope): void, string, ?string, string, ?string, ?int, string}> */
    public static function unnamed(): array
    {
        return [
            'a name of nothing' => [
                static function (Scope $scope): void {
                    $scope->reported('--', Casing::Snake, '--');
                },
                'empty', null, '--', null, null, '`--` gives no name',
            ],
            'a name that is taken' => [
                static function (Scope $scope): void {
                    $scope->reported('TAKEN', Casing::Pascal, 'TAKEN');
                },
                'taken', 'Taken', 'TAKEN', 'taken', null, '`Taken` names both `taken` and `TAKEN`',
            ],
            'a word that is kept' => [
                static function (Scope $scope): void {
                    $scope->reported('Type', Casing::Snake, 'Type');
                },
                'reserved', 'type', 'Type', null, null, '`type`, which names `Type`, is a word that is kept',
            ],
            'what is no name' => [
                static function (Scope $scope): void {
                    $scope->numbered('a-b', Casing::Snake, 'a b');
                },
                'malformed', 'a-b', 'a b', null, null, '`a-b`, which names `a b`, is no name',
            ],
            'a name too long' => [
                static function (Scope $scope): void {
                    $scope->reported('abcdefghi', Casing::Snake, 'a b c');
                },
                'long', 'abcdefghi', 'a b c', null, 8, 'the name of `a b c` is longer than 8 bytes',
            ],
            'a name too many' => [
                static function (Scope $scope): void {
                    $scope->numbered('more', Casing::Snake, 'More');
                },
                'full', null, 'More', null, 1, '`More` is one name more than the 1 a scope holds',
            ],
        ];
    }

    /** @param Closure(Scope): void $call */
    #[DataProvider('unnamed')]
    public function testASourceGivenNoNameSaysWhyByItsKind(
        Closure $call,
        string $kind,
        ?string $name,
        string $source,
        ?string $first,
        ?int $most,
        string $message,
    ): void {
        $scope = new Scope(Language::Rust, Place::Member)->bounded(1, 8);
        $scope->reported('taken', Casing::Pascal, 'taken');
        $refused = self::thrown(static function () use ($call, $scope): void {
            $call($scope);
        });

        self::assertInstanceOf(Unnamed::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame($kind, $refused->kind());
        self::assertSame($message, $refused->getMessage());
        self::assertSame(
            ['name' => $name, 'source' => $source, 'first' => $first, 'most' => $most],
            array_intersect_key(get_object_vars($refused), ['name' => 0, 'source' => 0, 'first' => 0, 'most' => 0]),
        );
    }

    public function testATextThatHoldsWhatANameWouldLoseIsRefusedWithTheFirstOfThem(): void
    {
        $scope = new Scope(Language::Rust, Place::Member);
        $said = [];
        $texts = [
            "caf\u{e9}" => "\u{e9}",
            "\u{438}\u{43c}\u{44f}" => "\u{438}",
            "cafe\u{301}" => "\u{301}",
            "a \u{661}" => "\u{661}",
            "a\u{1d400}" => "\u{1d400}",
            "a\u{2026}\u{431}\u{e9}" => "\u{431}",
        ];
        foreach ($texts as $text => $held) {
            $refused = self::thrown(static fn(): Named => $scope->reported($text, Casing::Snake, 'said'));
            self::assertInstanceOf(Unnamed::class, $refused);
            self::assertSame(
                ['malformed', $text, 'said', $held],
                [$refused->kind(), $refused->name, $refused->source, $refused->held],
            );
            $said[] = $refused->getMessage();
        }
        self::assertSame(
            "`caf\u{e9}`, which names `said`, holds `\u{e9}` (U+00E9), which no name can hold",
            $said[0],
        );
        self::assertSame(
            "`a\u{1d400}`, which names `said`, holds `\u{1d400}` (U+1D400), which no name can hold",
            $said[4],
        );

        // What ends a word beyond ASCII ends one, and nothing was taken for a text refused.
        self::assertSame('it_s_done', $scope->reported("It\u{2019}s done\u{2026}", Casing::Snake, 'a')->name);
        self::assertSame('a_b', $scope->reported("a\u{a0}\u{2013} b", Casing::Snake, 'b')->name);
        self::assertSame('caf', $scope->reported('caf', Casing::Snake, 'c')->name);

        // Any other refusal names no character, a malformed one among them.
        $numbered = self::thrown(static fn(): Named => $scope->numbered("caf\u{e9}", Casing::Snake, 'd'));
        self::assertInstanceOf(Unnamed::class, $numbered);
        self::assertSame(['malformed', null], [$numbered->kind(), $numbered->held]);
        $taken = self::thrown(static fn(): Named => $scope->reported('caf', Casing::Snake, 'e'));
        self::assertInstanceOf(Unnamed::class, $taken);
        self::assertSame(['taken', null], [$taken->kind(), $taken->held]);
    }

    public function testASourceGivenNoNameExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0023', 500, 'Not named', 'Rename it.', 'https://acme.example/errors');
        $refused = self::thrown(
            static fn(): Named => new Scope(Language::Php, Place::Type)->numbered('', Casing::Pascal, 'list'),
        );
        self::assertInstanceOf(Explain::class, $refused);
        $problem = $refused->explain($code);

        self::assertSame(
            ['ACME_E0023', 'A text cannot be given a name.', $refused->getMessage()],
            [$problem->code->code, $problem->what, $problem->detail()],
        );
    }

    public function testAScopeBoundedToNoNamesTakesNone(): void
    {
        $scope = new Scope(Language::Rust, Place::Type)->bounded(0, 0);
        $refused = self::thrown(static fn(): Named => $scope->numbered('A', Casing::Pascal, 'a'));

        self::assertInstanceOf(Unnamed::class, $refused);
        self::assertSame(['full', 0], [$refused->kind(), $refused->most]);
    }

    public function testAGeneratorNamesWhatItIsAskedNothingOfAsTheCrateDoes(): void
    {
        $tables = Tables::of('codegen');
        $header = $tables['HEADER'];
        $root = $tables['ROOT'];
        $namespace = $tables['NAMESPACE'];
        self::assertIsString($header);
        self::assertIsString($root);
        self::assertIsString($namespace);

        $files = new Generator(Language::Php)->files(['' => self::OBJECT]);

        self::assertSame(["{$root}.php"], array_map(static fn(File $file): string => $file->path, $files));
        self::assertStringContainsString("namespace {$namespace};", $files[0]->text());
        self::assertStringContainsString($header, $files[0]->text());
    }

    public function testTheWidthsOfAWholeNumberAreTheCrates(): void
    {
        $widths = Generator::widths();

        self::assertSame(Tables::of('codegen')['WIDTHS'], $widths);
        self::assertSame(['int32', 'i32'], $widths[2]);
    }

    public function testAModelReadsFromTheFirstDocumentOrTheOneItIsToldToStartAt(): void
    {
        $documents = [
            'pet.json' => self::PET,
            'owner.json' => '{"type": "object", "properties": {"pet": {"$ref": "pet.json#/$defs/Pet"}}}',
        ];

        // Each document of a name is a type of that name, whichever one the model is read from.
        $names = ['Pet' => 'Pet', 'owner' => 'Owner'];
        self::assertSame($names, new Model($documents)->names(Language::Rust));
        self::assertSame($names, new Model($documents, 'pet.json')->names(Language::Rust));
        self::assertSame($names, new Model($documents, 'owner.json')->names(Language::Php));
        self::assertSame(['Owner'], new Model($documents)->objects(Language::Python, 'owner'));
        self::assertNull(new Model($documents)->objects(Language::Python, 'Owner'));
    }

    public function testATypeNamedByANumberIsAnIntegerKeyOfItsNames(): void
    {
        $names = new Model(['' => '{"$defs": {"7": {"type": "object"}, "a": {"type": "string"}}}'])
            ->names(Language::Php);

        self::assertSame([7 => 'Type7', 'a' => 'A'], $names);
    }

    public function testWhatIsOpenedIsListedByPlace(): void
    {
        $opened = new Model(['' => '{"type": "object", "properties": {"mode": {"enum": ["on", "off"]},
            "shape": {"oneOf": [
                {"type": "object", "properties": {"kind": {"const": "dot"}}, "required": ["kind"]},
                {"type": "object", "properties": {"kind": {"const": "line"}}, "required": ["kind"]}
            ]}}}'])->opened();

        self::assertSame([['entry', 'field', 'mode']], $opened->open());
        self::assertSame(
            [['at' => ['entry', 'field', 'shape'], 'known' => ['dot', 'line']]],
            $opened->unions(),
        );
        $closed = new Model(['' => self::PET])->opened();
        self::assertSame([[], []], [$closed->open(), $closed->unions()]);
    }

    public function testAWritersCallsAnswerTheWriterItself(): void
    {
        $writer = new Writer(Language::Python);

        self::assertSame($writer, $writer->line('a = 1'));
        self::assertSame($writer, $writer->blank());
        self::assertSame($writer, $writer->open('def f():'));
        self::assertSame($writer, $writer->doc('What f does.'));
        self::assertSame($writer, $writer->comment('A note.'));
        self::assertSame($writer, $writer->close('pass'));
        self::assertSame($writer, $writer->indent());
        self::assertSame($writer, $writer->dedent());
        self::assertSame($writer, $writer->moduleDoc('The module.'));
        self::assertSame(
            "a = 1\n\ndef f():\n    \"\"\"What f does.\"\"\"\n    # A note.\npass\n\"\"\"The module.\"\"\"\n",
            $writer->text(),
        );
    }

    public function testTheMarksATextLosesItsMeaningByAreTheCrates(): void
    {
        // Each character of ASCII that prints, by what becomes of it within a line and at its start.
        $escaped = [];
        $named = [];
        $start = [];
        foreach (range(0x21, 0x7E) as $code) {
            $mark = chr($code);
            $within = Writer::inert("a{$mark}b");
            if ($within === "a\\{$mark}b") {
                $escaped[] = $mark;
            } elseif ($within !== "a{$mark}b") {
                $named[$mark] = substr($within, 1, -1);
            } elseif (Writer::inert("{$mark}a\n  {$mark} a {$mark}") === "\\{$mark}a\n\\{$mark} a {$mark}") {
                $start[] = $mark;
            }
        }
        $table = Tables::of('codegen')['INERT'] ?? null;

        self::assertIsArray($table);
        self::assertSame(['ESCAPED', 'NAMED', 'START'], array_keys($table));
        self::assertEqualsCanonicalizing($table['ESCAPED'], $escaped);
        self::assertSame($table['NAMED'], $named);
        self::assertEqualsCanonicalizing($table['START'], $start);
    }

    public function testATextMadeInertIsNoTagNoTestAndNoMarkdownInADocComment(): void
    {
        $text = "A pet.\n\n    exit(1);\n@psalm-type A = B\n{@inheritdoc} */\n>>> exit(2)\n"
            . '1. [a](b) https://a.example www.a.example';
        $inert = "A pet.\n\nexit(1);\n\\@psalm-type A = B\n{\\@inheritdoc} \\*/\n&gt;&gt;&gt; exit(2)\n"
            . '1\\. \\[a\\](b) https\\://a.example www\\.a.example';

        self::assertSame($inert, Writer::inert($text));
        self::assertSame(
            "/**\n * A pet.\n *\n * exit(1);\n * \\@psalm-type A = B\n * {\\@inheritdoc} \\*\\/\n"
                . " * &gt;&gt;&gt; exit(2)\n"
                . " * 1\\. \\[a\\](b) https\\://a.example www\\.a.example\n */\n",
            new Writer(Language::Php)->doc(Writer::inert($text))->text(),
        );
        self::assertSame('', Writer::inert(''));
    }

    public function testASpanIsCodeItsOwnBackticksDoNotEnd(): void
    {
        self::assertSame('`user.name`', Writer::span('user.name'));
        self::assertSame('``a`b``', Writer::span('a`b'));
        self::assertSame('`` `a` ``', Writer::span('`a`'));
        self::assertSame('`a b`', Writer::span("a\nb"));
        self::assertSame('` `', Writer::span(''));
        self::assertSame(
            "/** The key ``a*\\/`b``. */\n",
            new Writer(Language::Php)->doc('The key ' . Writer::span('a*/`b') . '.')->text(),
        );
    }

    public function testAPropertyIsNamedBareQuotedOrComputed(): void
    {
        self::assertSame('userId', Writer::property('userId'));
        self::assertSame('class', Writer::property('class'));
        self::assertSame('"user-id"', Writer::property('user-id'));
        self::assertSame('"1"', Writer::property('1'));
        self::assertSame('"größe"', Writer::property('größe'));
        self::assertSame("'user-id'", Writer::property('user-id', new Style()->prefer(Quote::Single)));
        self::assertSame('"user-id"', Writer::property('user-id', null));
        self::assertSame('"caf\xe9"', Writer::property('café', new Style()->ascii(true)));
        foreach (Language::TypeScript->reserved(Place::Member) as $name) {
            self::assertSame("[\"{$name}\"]", Writer::property($name));
        }
        self::assertSame("['__proto__']", Writer::property('__proto__', new Style()->prefer(Quote::Single)));
    }

    public function testAWriterCountsItsDepthAndNoLessThanNone(): void
    {
        $writer = new Writer(Language::Rust);
        $writer->indent()->indent();
        self::assertSame(2, $writer->depth());
        $writer->dedent()->dedent()->dedent();
        self::assertSame(0, $writer->depth());
    }

    public function testAWriterIndentsByWhatItIsGivenOrByItsLanguage(): void
    {
        $tab = new Writer(Language::TypeScript, Indent::tab())->open('{')->line('a;')->close('}');
        $three = new Writer(Language::TypeScript, Indent::spaces(3))->open('{')->line('a;')->close('}');
        $own = new Writer(Language::TypeScript)->open('{')->line('a;')->close('}');

        self::assertSame(
            ["{\n\ta;\n}\n", "{\n   a;\n}\n", "{\n  a;\n}\n"],
            [$tab->text(), $three->text(), $own->text()],
        );
    }

    public function testAnIndentIsSpacesOrATab(): void
    {
        self::assertSame(
            [0, 255, null],
            [Indent::spaces(0)->spaces, Indent::spaces(255)->spaces, Indent::tab()->spaces],
        );
        self::assertSame(['spaces' => 4], get_object_vars(Language::Rust->indent()));
    }

    /** @return array<string, array{int}> */
    public static function noIndent(): array
    {
        return ['below none' => [-1], 'past a byte' => [256]];
    }

    #[DataProvider('noIndent')]
    public function testAnIndentOfNoCountOfSpacesIsAValueError(int $spaces): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage("an indent is 0 to 255 spaces, not {$spaces}");
        Indent::spaces($spaces);
    }

    public function testAStyleChangedIsANewOne(): void
    {
        $style = new Style();
        $single = $style->prefer(Quote::Single);
        $ascii = $single->ascii(true);

        self::assertSame([Quote::Double, false], [$style->quote, $style->ascii]);
        self::assertSame([Quote::Single, false], [$single->quote, $single->ascii]);
        self::assertSame([Quote::Single, true], [$ascii->quote, $ascii->ascii]);
        self::assertSame(['quote' => Quote::Single, 'ascii' => true], get_object_vars($ascii));
        self::assertSame("'caf\\xe9'", Language::Python->literal('café', $ascii));
        self::assertSame(Language::Python->literal('café', $style), Language::Python->literal('café'));
        self::assertSame(Language::Python->literal('café', $style), Language::Python->literal('café', null));
    }

    public function testANameOfNoWordOrInKebabCaseIsNone(): void
    {
        self::assertNull(Language::Rust->identifier('-- !', Casing::Snake, Place::Variable));
        self::assertNull(Language::Rust->identifier('user id', Casing::Kebab, Place::Variable));
        self::assertSame('_2fa', Language::Rust->identifier('2fa', Casing::Snake, Place::Variable));
    }

    public function testAPlaceIsReadByItsName(): void
    {
        self::assertSame(Place::Function, Place::from('function'));
        self::assertSame(['Type', 'Function', 'Variable', 'Member'], array_map(
            static fn(Place $place): string => $place->name,
            Place::cases(),
        ));
    }

    public function testAGeneratorChangedIsANewOne(): void
    {
        $generator = new Generator(Language::Php);
        $named = $generator->root('Owner')->namespace('Acme\\Pets');

        self::assertNotSame($generator, $named);
        self::assertSame(Language::Php, $named->language);
        self::assertSame(['language' => Language::Php], get_object_vars($named));
        self::assertSame(['Root.php'], self::paths($generator->files(['' => self::OBJECT])));
        $files = $named->files(['' => self::OBJECT]);
        self::assertSame(['Owner.php'], self::paths($files));
        self::assertStringContainsString('namespace Acme\\Pets;', $files[0]->text());

        $shapes = $named->shapes();
        self::assertNotSame($named, $shapes);
        $files = $shapes->files(['' => self::OBJECT]);
        self::assertSame(['Shapes.php'], self::paths($files));
        self::assertStringContainsString("@phpstan-type Owner array{\n *     a: string,\n * }", $files[0]->text());
    }

    public function testAGeneratorIsAskedForDefaultsAndForWhatRustAloneWrites(): void
    {
        $documents = ['' => self::DEFAULTED];
        $php = new Generator(Language::Php);
        self::assertStringContainsString('int|_Unset $a = _Unset::Unset,', $php->files($documents)[0]->text());
        self::assertStringContainsString('int $a = 3,', $php->defaults()->files($documents)[0]->text());

        $rust = new Generator(Language::Rust);
        $texts = static fn(Generator $generator): string => implode('', array_map(
            static fn(File $file): string => $file->text(),
            $generator->files($documents),
        ));
        self::assertStringContainsString('super::_some', $texts($rust));
        self::assertStringNotContainsString('super::_some', $texts($rust->singleOption()));
        self::assertStringContainsString('Dot(super::RootShapeDot)', $texts($rust));
        self::assertStringContainsString("Dot {\n        at: i64,\n    }", $texts($rust->fieldsInPlace()));
    }

    /**
     * The schema of {@see self::SECRET} without its marks: a reading that is told of no keyword of the
     * caller's refuses one.
     *
     * @return array<string, string>
     */
    private static function unmarked(): array
    {
        return ['' => str_replace(', "x-secret": true', '', self::SECRET)];
    }

    /** The classes of a schema whose secrets a keyword marks, made here and printed. */
    public function testAClassThatHoldsASecretPrintsNoneOfIt(): void
    {
        $generator = new Generator(Language::Php)->namespace('Lunarlight\\Codegen\\Written');
        $documents = ['' => self::SECRET];
        $files = $generator->files($documents, secret: 'x-secret');
        self::assertEquals($files, $generator->kept($documents, static fn(): null => null, null, 'x-secret'));
        foreach ($files as $file) {
            eval(substr($file->text(), \strlen('<?php')));
        }
        $made = static function (string $class, mixed ...$held): object {
            $named = "Lunarlight\\Codegen\\Written\\{$class}";
            self::assertTrue(class_exists($named, false));

            return new $named(...$held);
        };
        $login = $made('LoginValue', user: 'hunter2');
        $account = $made('Account', name: 'seen', key: 'hunter2', keys: ['hunter2'], login: $login);
        ob_start();
        var_dump([$account, $login]);
        $said = ob_get_clean() . print_r([$account, $login], true);

        self::assertStringNotContainsString('hunter2', $said);
        self::assertStringContainsString('[REDACTED]', $said);
        self::assertStringContainsString('seen', $said);
        // What reads a property reads its value.
        self::assertSame('hunter2', get_object_vars($account)['key']);
        $unmarked = implode('', array_map(
            static fn(File $file): string => $file->text(),
            $generator->files(self::unmarked()),
        ));
        self::assertStringNotContainsString('REDACTED', $unmarked);
    }

    public function testAShapeThatWouldPrintASecretIsRefused(): void
    {
        $shapes = new Generator(Language::Php)->shapes();
        $documents = ['' => self::SECRET];
        $refused = self::thrown(static fn(): array => $shapes->files($documents, null, 'x-secret'));

        self::assertInstanceOf(Shown::class, $refused);
        self::assertSame('shown', $refused->kind());
        self::assertSame(['Account', 'Key', 'Login', 'LoginValue'], $refused->types());
        self::assertSame(
            '`Account`, `Key`, `Login`, `LoginValue` would print a secret as a shape',
            $refused->getMessage(),
        );
        self::assertEquals($refused, self::thrown(
            static fn(): array => $shapes->kept($documents, static fn(): null => null, null, 'x-secret'),
        ));
        self::assertSame(['Shapes.php'], self::paths($shapes->files(self::unmarked())));

        // Asked for by name, Python's say where the secrets are, and PHP's are refused all the same.
        $asked = $shapes->shapesWithSecrets();
        self::assertNotSame($shapes, $asked);
        self::assertEquals($refused, self::thrown(
            static fn(): array => $asked->files($documents, null, 'x-secret'),
        ));
        $python = new Generator(Language::Python);
        self::assertInstanceOf(Shown::class, self::thrown(
            static fn(): array => $python->shapes()->files($documents, null, 'x-secret'),
        ));
        $files = $python->shapesWithSecrets()->files($documents, null, 'x-secret');
        self::assertContains('_hidden.py', self::paths($files));

        $code = Code::declare('ACME_E0023', 500, 'Not generated', 'Ask for classes.', 'https://acme.example/errors');
        $problem = $refused->explain($code);
        self::assertSame(
            ['ACME_E0023', 'A type that holds a secret would print it.', $refused->getMessage()],
            [$problem->code->code, $problem->what, $problem->detail()],
        );
    }

    public function testADescriptionIsPlainTextUnlessTheGeneratorIsAskedForItsMarkdown(): void
    {
        $description = 'A **pet**.\n\n```\nexit(1);\n```\n@var int */';
        $documents = ['' => '{"$defs": {"Pet": {"type": "string", "description": "' . $description . '"}}}'];
        $generator = new Generator(Language::Rust);
        $live = $generator->liveMarkdown();

        self::assertNotSame($generator, $live);
        self::assertSame(Language::Rust, $live->language);
        $plain = $generator->files($documents)[1]->text();
        self::assertStringContainsString("/// A \\*\\*pet\\*\\*.\n", $plain);
        self::assertStringNotContainsString('```', $plain);
        // The block is text to rustdoc, which would run it as a test, and the rest is Markdown.
        self::assertStringContainsString(
            "/// A **pet**.\n///\n/// \\`\\`\\`\n/// exit(1);\n/// \\`\\`\\`\n/// @var int */\n",
            $live->files($documents)[1]->text(),
        );
        // The comment is closed by the generator alone.
        $typed = new Generator(Language::TypeScript)->liveMarkdown()->files($documents);
        self::assertSame(['index.ts', 'pet.ts'], self::paths($typed));
        self::assertStringContainsString(" * ```\n * @var int *\\/\n */\n", $typed[1]->text());
    }

    public function testAGeneratorReadsFromTheFirstDocumentOrTheOneItIsToldToStartAt(): void
    {
        $documents = [
            'pet.json' => self::PET,
            'owner.json' => '{"type": "object", "properties": {"pet": {"$ref": "pet.json#/$defs/Pet"}}}',
        ];
        $generator = new Generator(Language::TypeScript);
        $first = $generator->files($documents);

        self::assertSame(['index.ts', 'owner.ts', 'pet.ts'], self::paths($first));
        self::assertEquals($first, $generator->files($documents, 'pet.json'));
        self::assertEquals($first, $generator->files($documents, 'owner.json'));
        self::assertEquals($first, $generator->kept($documents, static fn(): null => null, 'owner.json'));
    }

    public function testADocumentNamedByANumberIsReadUnderItsName(): void
    {
        self::assertSame(['Type7.php'], self::paths(new Generator(Language::Php)->files(['7' => self::OBJECT], '7')));
    }

    public function testAGrammarIsHandedEachFileUntilOneIsNotReadBack(): void
    {
        $refused = self::thrown(fn(): array => new Generator(Language::Rust)->kept(
            ['' => self::PET],
            function (File $file): ?string {
                $this->handed[] = $file->path;

                return $file->path === 'mod.rs' ? 'expected an item' : null;
            },
        ));

        self::assertInstanceOf(Unread::class, $refused);
        self::assertSame(['mod.rs'], $this->handed);
        self::assertSame(
            ['mod.rs', 'expected an item', 'unread', 'mod.rs is not read back: expected an item'],
            [$refused->path, $refused->reason(), $refused->kind(), $refused->getMessage()],
        );
        self::assertSame(['path' => 'mod.rs'], array_intersect_key(get_object_vars($refused), ['path' => true]));
    }

    public function testAGrammarThatReadsEveryFileKeepsThemAll(): void
    {
        $generator = new Generator(Language::Rust);
        $kept = $generator->kept(['' => self::PET], static fn(File $file): ?string => null);

        self::assertSame(self::paths($generator->files(['' => self::PET])), self::paths($kept));
        self::assertSame(['mod.rs', 'pet.rs'], self::paths($kept));
    }

    public function testWhatAGrammarThrowsIsThrownAsItIsAndNoFileIsAskedAfter(): void
    {
        $refused = self::thrown(fn(): array => new Generator(Language::Rust)->kept(
            ['' => self::PET],
            function (File $file): never {
                $this->handed[] = $file->path;

                throw new LogicException('the grammar broke');
            },
        ));

        self::assertSame(
            [LogicException::class, 'the grammar broke', ['mod.rs']],
            [$refused::class, $refused->getMessage(), $this->handed],
        );
    }

    public function testNamesWrittenAlikeAreRefusedUnlessTheyAreNumbered(): void
    {
        $generator = new Generator(Language::Php);
        $documents = ['' => self::ALIKE];
        $refused = self::thrown(static fn(): array => $generator->files($documents));

        self::assertInstanceOf(Collided::class, $refused);
        self::assertSame('collided', $refused->kind());
        self::assertSame(
            '`AB` names both `a-b` and `a_b`; in `AB`, `cD` names both `c-d` and `c_d`',
            $refused->getMessage(),
        );
        self::assertSame(
            [
                ['name' => 'AB', 'within' => null, 'first' => 'a-b', 'second' => 'a_b'],
                ['name' => 'cD', 'within' => 'AB', 'first' => 'c-d', 'second' => 'c_d'],
            ],
            array_map(get_object_vars(...), $refused->collisions()),
        );
        self::assertEquals($refused->collisions(), self::collisions($generator, $documents));
        $numbered = $generator->numbered();
        self::assertNotSame($generator, $numbered);
        self::assertSame(['AB.php', 'AB2.php', '_Json.php', '_Unset.php'], self::paths($numbered->files($documents)));
    }

    public function testNamesWrittenAlikeExplainThemselvesAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0022', 500, 'Not generated', 'Rename it.', 'https://acme.example/errors');
        $refused = self::thrown(static fn(): array => new Generator(Language::Php)->files(['' => self::ALIKE]));
        self::assertInstanceOf(Explain::class, $refused);
        $problem = $refused->explain($code);

        self::assertSame(
            ['ACME_E0022', 'Two names of a schema are written alike.', $refused->getMessage()],
            [$problem->code->code, $problem->what, $problem->detail()],
        );
    }

    public function testAFileNotReadBackExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0021', 500, 'Not generated', 'Report it.', 'https://acme.example/errors');
        $refused = self::thrown(static fn(): array => new Generator(Language::Python)->kept(
            ['' => self::PET],
            static fn(): string => 'unexpected indent',
        ));
        self::assertInstanceOf(Explain::class, $refused);
        $problem = $refused->explain($code);

        self::assertSame(
            [
                'ACME_E0021',
                'A generated file could not be read back as code.',
                'No file was written.',
                '__init__.py is not read back: unexpected indent',
            ],
            [$problem->code->code, $problem->what, $problem->means, $problem->detail()],
        );
    }

    /** @return array<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function misgiven(): array
    {
        $generator = new Generator(Language::Php);

        return [
            'documents that are no schema' => [
                static fn(): array => $generator->files(['pet.json' => '{"type": 7}']),
                ValueError::class,
                'the documents are not a schema: ',
            ],
            'documents that are not JSON' => [
                static fn(): array => $generator->files(['pet.json' => '{']),
                ValueError::class,
                'the documents are not a schema: the text is not JSON within the limits, in "pet.json" at byte 1',
            ],
            'no document' => [
                static fn(): array => $generator->files([]),
                ValueError::class,
                'the documents are not a schema: ',
            ],
            'an entry no document is' => [
                static fn(): array => $generator->files(['' => '{}'], 'other.json'),
                ValueError::class,
                'the documents are not a schema: ',
            ],
            'a text that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => $generator->files(['' => 7]),
                TypeError::class,
                "a document's text is a string",
            ],
            'a text that is not UTF-8' => [
                static fn(): array => $generator->files(['' => "\xFF"]),
                ValueError::class,
                "a document's text is not UTF-8",
            ],
            'a model of documents that are no schema' => [
                static fn(): Model => new Model(['pet.json' => '{"type": 7}']),
                ValueError::class,
                'the documents are not a schema: ',
            ],
            'a model of a text that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Model => new Model(['' => 7]),
                TypeError::class,
                "a document's text is a string",
            ],
            'a model asked of no language' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => new Model(['' => self::PET])->names('rust'),
                TypeError::class,
                'language',
            ],
            'a grammar that is no callable' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => $generator->kept(['' => '{}'], new stdClass()),
                TypeError::class,
                'a grammar is a callable that is handed a File',
            ],
            'a grammar that answers neither' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => $generator->kept(['' => self::OBJECT], static fn(): int => 7),
                TypeError::class,
                'a grammar answers null or a string',
            ],
            'a place that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): array => Language::Rust->reserved('type'),
                TypeError::class,
                'place',
            ],
            'a casing that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): ?string => Language::Rust->identifier('a', 'snake', Place::Type),
                TypeError::class,
                'casing',
            ],
            'a style that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): string => Language::Rust->literal('a', new stdClass()),
                TypeError::class,
                'style',
            ],
        ];
    }

    /**
     * @param Closure(): mixed $call
     * @param class-string<Throwable> $class
     */
    #[DataProvider('misgiven')]
    public function testWhatIsNoValueOfAParameterIsRefused(Closure $call, string $class, string $message): void
    {
        $this->expectException($class);
        $this->expectExceptionMessage($message);
        $call();
    }

    /** @return array<string, array{Closure(): mixed}> */
    public static function miscounted(): array
    {
        return [
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'a casing of nothing' => [static fn(): string => Casing::Snake->of()],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'the words of nothing' => [static fn(): array => Casing::words()],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'an indent asked of more' => [static fn(): Indent => Language::Php->indent(4)],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'the words reserved nowhere' => [static fn(): array => Language::Rust->reserved()],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'a word reserved nowhere' => [static fn(): bool => Language::Rust->isReserved('type')],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'a word kept clear of nowhere' => [static fn(): string => Language::Rust->unreserved('type')],
            'a name in no place' => [
                // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
                static fn(): ?string => Language::Rust->identifier('user id', Casing::Snake),
            ],
            // @phpstan-ignore arguments.count (handed wrong on purpose, to be refused)
            'a literal of nothing' => [static fn(): string => Language::Rust->literal()],
        ];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('miscounted')]
    public function testACallOfTooFewOrTooManyArgumentsIsRefusedAsPhpRefusesIt(Closure $call): void
    {
        $refused = self::thrown($call);

        self::assertSame(ArgumentCountError::class, $refused::class);
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $made = [
            File::class => new Generator(Language::Php)->files(['' => self::OBJECT])[0],
            Indent::class => Indent::tab(),
            Collided::class => self::thrown(
                static fn(): array => new Generator(Language::Php)->files(['' => self::ALIKE]),
            ),
            Collision::class => self::collisions(new Generator(Language::Php), ['' => self::ALIKE])[0],
            Shown::class => self::thrown(static fn(): array => new Generator(Language::Php)->shapes()->files(
                ['' => self::SECRET],
                null,
                'x-secret',
            )),
            Unread::class => self::thrown(static fn(): array => new Generator(Language::Php)->kept(
                ['' => self::OBJECT],
                static fn(): string => 'no',
            )),
            Named::class => new Scope(Language::Php, Place::Type)->numbered('Pet', Casing::Pascal, 'pet'),
            Opened::class => new Model(['' => self::PET])->opened(),
            Unnamed::class => self::thrown(
                static fn(): Named => new Scope(Language::Php, Place::Type)->numbered('', Casing::Pascal, 'pet'),
            ),
        ];
        $scope = self::class;
        foreach (array_keys($made) as $class) {
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
        foreach ($made as $class => $object) {
            $refused = self::thrown(static fn(): mixed => new ReflectionMethod($class, '__construct')->invoke($object));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }

    /**
     * `names`, in the order of their bytes, as the crate's tables write them.
     *
     * @param list<string> $names
     * @return list<string>
     */
    private static function sorted(array $names): array
    {
        sort($names, SORT_STRING);

        return $names;
    }

    /**
     * The paths of `files`.
     *
     * @param list<File> $files
     * @return list<string>
     */
    private static function paths(array $files): array
    {
        return array_map(static fn(File $file): string => $file->path, $files);
    }

    /**
     * The collisions `generator` refuses `documents` for.
     *
     * @param array<array-key, string> $documents
     * @return non-empty-list<Collision>
     */
    private static function collisions(Generator $generator, array $documents): array
    {
        try {
            $generator->files($documents);
        } catch (Collided $refused) {
            return $refused->collisions();
        }

        throw new RuntimeException('it was not refused');
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }

        return 'made';
    }

    /** @param Closure(): mixed $call */
    private static function thrown(Closure $call): Throwable
    {
        try {
            $call();
        } catch (Throwable $thrown) {
            return $thrown;
        }

        throw new RuntimeException('it was not refused');
    }
}
