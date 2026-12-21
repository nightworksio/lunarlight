<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Error;
use LogicException;
use Lunarlight\Codegen\Casing;
use Lunarlight\Codegen\Collided;
use Lunarlight\Codegen\Collision;
use Lunarlight\Codegen\File;
use Lunarlight\Codegen\Generator;
use Lunarlight\Codegen\Indent;
use Lunarlight\Codegen\Language;
use Lunarlight\Codegen\Place;
use Lunarlight\Codegen\Quote;
use Lunarlight\Codegen\Style;
use Lunarlight\Codegen\Unread;
use Lunarlight\Codegen\Writer;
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
 * writer's calls chained and its depth, an indent and a style made and changed, a generator's
 * documents and grammar, what a file not read back holds and explains, what is refused before the
 * crate is asked, and that only the extension makes a file, an indent or a refusal.
 */
final class CodegenClassesTest extends TestCase
{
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
        self::assertSame($tables['CASINGS'], self::sorted(array_map(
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
            Unread::class => self::thrown(static fn(): array => new Generator(Language::Php)->kept(
                ['' => self::OBJECT],
                static fn(): string => 'no',
            )),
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
