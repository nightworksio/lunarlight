<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Yaml\Document;
use Lunarlight\Yaml\Edit;
use Lunarlight\Yaml\Key;
use Lunarlight\Yaml\Limits;
use Lunarlight\Yaml\Mapping;
use Lunarlight\Yaml\MergeKeys;
use Lunarlight\Yaml\Node;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Quoting;
use Lunarlight\Yaml\Reason;
use Lunarlight\Yaml\Sequence;
use Lunarlight\Yaml\Style;
use Lunarlight\Yaml\Tree;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Yaml\`, for what the vectors do not ask: the crate's tables, what
 * options hold, a value read through each of its methods, a mapping's and a sequence's members, a
 * text that is not UTF-8, what a refusal holds and explains, what an edit refuses before the crate
 * is asked, and that only the extension makes a document, a value or a refusal.
 */
final class YamlClassesTest extends TestCase
{
    private const string TEXT = "name: deploy\non: push\nretries: 3\nratio: 0.5\nlive: true\nnothing: ~\n"
        . "env: &env {REGION: eu}\njobs:\n  - env: *env\n  - 'quoted'\n";

    public function testTheTablesAreTheCrates(): void
    {
        $tables = Tables::of('yaml');
        $limits = new Limits();
        $options = new Options();

        self::assertSame(
            [
                'LIMITS' => $tables['LIMITS'],
                'MERGE_KEYS' => $tables['MERGE_KEYS'],
                'QUOTING' => $tables['QUOTING'],
                'VALUES' => $tables['VALUES'],
            ],
            [
                'LIMITS' => ['bytes' => $limits->mostBytes(), 'depth' => $limits->mostDepth()],
                'MERGE_KEYS' => array_map(static fn(MergeKeys $keys): string => $keys->value, MergeKeys::cases()),
                'QUOTING' => array_map(static fn(Quoting $quoting): string => $quoting->value, Quoting::cases()),
                'VALUES' => $options->values,
            ],
        );
        self::assertSame([Limits::MOST_BYTES, Limits::MOST_DEPTH], [$limits->mostBytes(), $limits->mostDepth()]);
        self::assertSame(Options::VALUES, $options->values);
    }

    public function testOptionsHoldWhatEachMethodSets(): void
    {
        $default = new Options();
        $set = $default->limits(new Limits()->bytes(10)->depth(2))->values(7)->tags(true)
            ->mergeKeys(MergeKeys::Plain)->quoting(Quoting::Yaml11);

        self::assertSame(
            [Limits::MOST_BYTES, Limits::MOST_DEPTH, Options::VALUES, false, MergeKeys::Refused, Quoting::Core],
            [
                $default->limits->mostBytes(),
                $default->limits->mostDepth(),
                $default->values,
                $default->tags,
                $default->mergeKeys,
                $default->quoting,
            ],
        );
        self::assertSame(
            [10, 2, 7, true, MergeKeys::Plain, Quoting::Yaml11],
            [
                $set->limits->mostBytes(),
                $set->limits->mostDepth(),
                $set->values,
                $set->tags,
                $set->mergeKeys,
                $set->quoting,
            ],
        );
    }

    /** @return array<string, array{Closure(): mixed}> */
    public static function belowZero(): array
    {
        return [
            'bytes' => [static fn(): Limits => new Limits()->bytes(-1)],
            'a depth' => [static fn(): Limits => new Limits()->depth(-1)],
            'values' => [static fn(): Options => new Options()->values(-1)],
        ];
    }

    /** @param Closure(): mixed $bound */
    #[DataProvider('belowZero')]
    public function testABoundBelowZeroIsAValueError(Closure $bound): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a limit is a count from 0, not -1');
        $bound();
    }

    public function testAValueIsReadThroughEachOfItsMethods(): void
    {
        $document = Yaml::read(self::TEXT);
        $root = $document->root();

        self::assertCount(12, $document);
        self::assertSame(['mapping', 0, null, null], [$root->kind, $root->at, $root->tag, $root->style]);
        self::assertSame(
            ['deploy', 'push', 3, 0.5, true, true],
            [
                $root->get('name')?->asString(),
                $root->get('on')?->asString(),
                $root->get('retries')?->asInt(),
                $root->get('ratio')?->asFloat(),
                $root->get('live')?->asBool(),
                $root->get('nothing')?->isNull(),
            ],
        );
        self::assertSame(
            [null, null, null, null, false],
            [
                $root->asString(),
                $root->get('ratio')?->asInt(),
                $root->get('retries')?->asFloat(),
                $root->get('name')?->asBool(),
                $root->isNull(),
            ],
        );
        self::assertSame(
            [null, null, null, null],
            [$root->get('absent'), $root->item(0), $root->get('jobs')?->item(-1), $root->get('jobs')?->item(2)],
        );
        $region = $root->get('jobs')?->item(0)?->get('env')?->get('REGION');
        self::assertSame(['eu', 'string', Style::Plain], [$region?->value(), $region?->kind, $region?->style]);
        $quoted = $root->get('jobs')?->item(1);
        self::assertSame([Style::Single, 113, 113], [$quoted?->style, $quoted?->at, $quoted?->textAt(self::TEXT)]);
        self::assertSame(
            [null, 3, 0.5, true, 'push'],
            [
                $root->get('nothing')?->value(),
                $root->get('retries')?->value(),
                $root->get('ratio')?->value(),
                $root->get('live')?->value(),
                $root->get('on')?->value(),
            ],
        );
    }

    public function testAMappingAndASequenceListTheirMembers(): void
    {
        $root = Yaml::read(self::TEXT)->root();
        $mapping = $root->value();
        $jobs = $root->get('jobs')?->value();
        self::assertInstanceOf(Mapping::class, $mapping);
        self::assertInstanceOf(Sequence::class, $jobs);

        self::assertCount(8, $mapping);
        $members = $mapping->members();
        self::assertSame(
            ['name', 'on', 'retries', 'ratio', 'live', 'nothing', 'env', 'jobs'],
            array_map(static fn(array $member): string => $member[0]->name(), $members),
        );
        [$key, $value] = $members[2];
        self::assertInstanceOf(Key::class, $key);
        self::assertInstanceOf(Node::class, $value);
        self::assertSame([22, 3], [$key->at, $value->asInt()]);
        self::assertSame('deploy', $mapping->get('name')?->asString());
        self::assertNull($mapping->get('absent'));

        self::assertCount(2, $jobs);
        $kinds = array_map(static fn(Node $item): string => $item->kind, $jobs->items());
        self::assertSame(['mapping', 'string'], $kinds);
        self::assertSame('quoted', $jobs->get(1)?->asString());
        self::assertNull($jobs->get(2));
    }

    public function testAnAliasIsTheValueItsAnchorIsOn(): void
    {
        $root = Yaml::read(self::TEXT)->root();

        self::assertSame($root->get('env')?->at, $root->get('jobs')?->item(0)?->get('env')?->at);
    }

    public function testEveryDocumentOfAStreamIsRead(): void
    {
        $documents = Yaml::readAll("a: 1\n---\n- b\n", new Options());

        self::assertSame(
            [1, 'b'],
            [$documents[0]->root()->get('a')?->asInt(), $documents[1]->root()->item(0)?->asString()],
        );
        self::assertSame([], Yaml::readAll("# nothing\n"));
    }

    public function testATaggedScalarIsReadWhereTagsAreTaken(): void
    {
        $node = Yaml::read('password: !secret db_password', new Options()->tags(true))->root()->get('password');

        self::assertSame(['!secret', 'db_password'], [$node?->tag, $node?->asString()]);
        self::assertSame([10, 18], [$node?->at, $node?->textAt('password: !secret db_password')]);
    }

    public function testATextThatIsNotUtf8IsRefusedAtItsFirstByteThatIsNoCharacter(): void
    {
        $refused = self::refused(static fn(): mixed => Yaml::read("a: 1\nb: \xFF\n"));

        self::assertSame([Reason::Syntax, 'syntax', 8, 2, null], [
            $refused->reason,
            $refused->kind(),
            $refused->at,
            $refused->textLine,
            $refused->limit,
        ]);
        self::assertSame(Reason::Syntax, $refused->reason());
        self::assertSame('line 2: the text is not YAML', $refused->getMessage());
        self::assertSame(
            [
                'id' => 'lines.on_line',
                'arguments' => ['line' => 2, 'fault' => ['id' => 'yaml.kind.syntax', 'arguments' => []]],
            ],
            $refused->said(),
        );
        self::assertSame(
            'syntax',
            self::refused(static fn(): mixed => Edit::read("\xFF"))->kind(),
        );
    }

    public function testARefusalHoldsTheBoundTheTextPassed(): void
    {
        $small = new Options()->limits(new Limits()->bytes(2));
        $refused = self::refused(static fn(): mixed => Yaml::read('a: 1', $small));

        self::assertSame([Reason::TooLarge, 2, 1], [$refused->reason, $refused->limit, $refused->textLine]);
        self::assertSame(
            [Reason::TooDeep, 1],
            (static function (): array {
                $refused = self::refused(
                    static fn(): mixed => Yaml::read('[[1]]', new Options()->limits(new Limits()->depth(1))),
                );

                return [$refused->reason, $refused->limit];
            })(),
        );
        $many = self::refused(static fn(): mixed => Yaml::read("a: [1, 2]\nb: 3\n", new Options()->values(6)));
        self::assertSame([Reason::TooMany, 6], [$many->reason, $many->limit]);
    }

    public function testARefusalExplainsItselfAsTheCrateDoes(): void
    {
        $refused = self::refused(static fn(): mixed => Yaml::read("a: 1\na: 2\n"));
        $code = Code::declare('ACME_E0010', 422, 'No file', 'Send another.', 'https://acme.example/errors');
        $explained = self::explained($refused, $code);

        self::assertSame(
            ['ACME_E0010', 'The YAML says more than this application reads.', 'Give each key of a mapping once.'],
            [$explained->code->code, $explained->what, $explained->todo],
        );
        self::assertSame('line 2: a mapping has a key twice', $explained->detail());
    }

    public function testAnEditWritesOneScalarOfEachKind(): void
    {
        $text = "# kept\na: 1 # here\n";
        $written = [];
        foreach ([null, true, 2, 'b'] as $value) {
            $file = Edit::read($text);
            $file->set(['a'], $value);
            $written[] = $file->text();
        }

        self::assertSame(
            ["# kept\na: null # here\n", "# kept\na: true # here\n", "# kept\na: 2 # here\n", "# kept\na: b # here\n"],
            $written,
        );
        $file = Edit::read($text, new Options());
        $file->put(['c', 'd'], 'e');
        self::assertSame("# kept\na: 1 # here\nc:\n  d: e\n", $file->text());
        self::assertSame($text, $file->original());
        self::assertSame('e', $file->get(['c', 'd'])?->asString());
        self::assertCount(4, $file->document() ?? []);
    }

    public function testAFileIsEditedOneEditAfterAnother(): void
    {
        $file = Edit::read("# kept\nhosts:\n  - a\nport: 80\n");
        $file->set(['port'], 81);
        $file->push(['hosts'], 'b');
        $file->insertAt(['hosts'], 0, 'z');
        $file->removeAt(['hosts'], 1);
        $file->put(['service', 'url'], 'http://b');

        self::assertSame("# kept\nhosts:\n  - z\n  - b\nport: 81\nservice:\n  url: http://b\n", $file->text());
        self::assertSame("# kept\nhosts:\n  - a\nport: 80\n", $file->original());
        self::assertSame(['b', 81], [$file->get(['hosts', '1'])?->asString(), $file->get(['port'])?->asInt()]);
        self::assertNull($file->get(['hosts', '2']));
    }

    public function testARefusedEditLeavesTheFileAsItWas(): void
    {
        $file = Edit::read("a: [1]\n");
        $refused = self::refused(static function () use ($file): mixed {
            $file->set(['b'], null);

            return null;
        });

        self::assertSame([Reason::NoPath, "a: [1]\n"], [$refused->reason, $file->text()]);
        self::assertSame(1, $file->get(['a', '0'])?->asInt());
        $empty = Edit::read('# none');
        self::assertNull($empty->document());
        self::assertNull($empty->get([]));
        $refused = self::refused(static function () use ($empty): mixed {
            $empty->push(['a'], 1);

            return null;
        });
        self::assertSame([Reason::Empty, 6], [$refused->reason, $refused->at]);
        $empty->put(['a'], 1);
        self::assertSame("# none\na: 1\n", $empty->text());
    }

    public function testAnItemIsAddedAndTakenOutWithTheCommentsAroundItKept(): void
    {
        $text = "a:\n  # one\n  - 1 # own\n  # two\n  - 2\n";
        $pushed = Edit::read($text);
        $pushed->push(['a'], 'x');
        $inserted = Edit::read($text, new Options());
        $inserted->insertAt(['a'], 1, null);
        $removed = Edit::read($text);
        $removed->removeAt(['a'], 0);

        self::assertSame("{$text}  - x\n", $pushed->text());
        self::assertSame("a:\n  # one\n  - 1 # own\n  - null\n  # two\n  - 2\n", $inserted->text());
        self::assertSame("a:\n  # one\n  # two\n  - 2\n", $removed->text());
        $refused = self::refused(static function (): mixed {
            Edit::read("- |\n  x\n- y\n    # c\n")->removeAt([], 1);

            return null;
        });
        self::assertSame(Reason::Layout, $refused->reason);
    }

    public function testAnEditWritesASequenceAMappingAndATextWithItsTag(): void
    {
        $file = Edit::read("keys: none # for now\nport: 80\n", new Options()->tags(true));
        $token = Tree::tagged('!secret', 'b_token');
        $file->set(['keys'], Tree::sequence(['a', Tree::mapping([['id', 2], ['token', $token], ['on', null]])]));
        self::assertSame(
            "keys: # for now\n  - a\n  - id: 2\n    token: !secret b_token\n    on: null\nport: 80\n",
            $file->text(),
        );
        $file->push(['keys'], Tree::sequence([]));
        $file->insertAt(['keys'], 0, Tree::mapping([]));
        $file->putAt(['name'], 1, true);
        self::assertSame('sequence', $file->get(['keys', '3'])?->kind);
        self::assertSame(
            "keys: # for now\n  - {}\n  - a\n  - id: 2\n    token: !secret b_token\n    on: null\n"
                . "  - []\nname: true\nport: 80\n",
            $file->text(),
        );
    }

    public function testAValueIsBuiltAsDeepAsItSays(): void
    {
        $file = Edit::read("a: 1\n");
        $refused = self::refused(static function () use ($file): mixed {
            $file->set(['a'], self::nested(Tree::MOST_DEPTH));

            return null;
        });

        self::assertSame(Reason::TooDeep, $refused->reason);
    }

    /** Sequences and mappings by turns, `depth` deep. */
    private static function nested(int $depth): Tree
    {
        $nested = Tree::sequence([]);
        for ($level = 1; $level < $depth; $level++) {
            $nested = $level % 2 === 0 ? Tree::sequence([$nested, 1]) : Tree::mapping([['k', $nested], ['l', 1]]);
        }

        return $nested;
    }

    public function testAKeyLongerThanALineTakesIsRefusedBeforeItIsWritten(): void
    {
        $file = Edit::read("a: 1\n");
        $refused = self::refused(static function () use ($file): mixed {
            $file->put([str_repeat('k', 1025)], 1);

            return null;
        });

        self::assertSame([Reason::LongKey, 'long_key'], [$refused->reason, $refused->kind()]);
        self::assertSame("a: 1\n", $file->text());
        $file->put([str_repeat('k', 1024)], 1);
        self::assertSame("a: 1\n" . str_repeat('k', 1024) . ": 1\n", $file->text());
    }

    /** @return iterable<string, array{string, string}> */
    public static function textsByTheirLineEnds(): iterable
    {
        yield 'a line feed first, of two kinds' => ["a: 1\nc: 3\r\n", "a: 1\nc: 3\r\nb: 2\n"];
        yield 'a CRLF first, of two kinds' => ["a: 1\r\nc: 3\n", "a: 1\r\nc: 3\nb: 2\r\n"];
        yield 'a lone return, which YAML reads as a line end' => ["a: 1\rc: 3", "a: 1\rc: 3\rb: 2\r"];
        yield 'no line end' => ['a: 1', "a: 1\nb: 2\n"];
        yield 'a CRLF alone' => ["a: 1\r\n", "a: 1\r\nb: 2\r\n"];
    }

    #[DataProvider('textsByTheirLineEnds')]
    public function testAKeyPutTakesTheLineEndOfTheTextsFirstLine(string $text, string $added): void
    {
        $file = Edit::read($text);
        $file->put(['b'], 2);

        self::assertSame($added, $file->text());
    }

    /** @return array<string, array{Closure(): mixed, class-string, string}> */
    public static function miswritten(): array
    {
        return [
            'a step that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): ?Node => Edit::read('a: 1')->get([1]),
                TypeError::class,
                'a step is a string',
            ],
            'a step that is not UTF-8' => [
                static fn(): ?Node => Edit::read('a: 1')->get(["\xFF"]),
                ValueError::class,
                'a step is UTF-8',
            ],
            'a step to set that is no string' => [
                static function (): mixed {
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    Edit::read('a: 1')->set([1], 2);

                    return null;
                },
                TypeError::class,
                'a step is a string',
            ],
            'a value that is no scalar' => [
                static function (): mixed {
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    Edit::read('a: 1')->put(['a'], 1.5);

                    return null;
                },
                TypeError::class,
                'a value is null, a bool, an int, a string or a Lunarlight\Yaml\Tree',
            ],
            'a value that is not UTF-8' => [
                static function (): mixed {
                    Edit::read('a: 1')->push(['a'], "\xFF");

                    return null;
                },
                ValueError::class,
                'a value is UTF-8',
            ],
            'an item that is no value' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Tree => Tree::sequence([1.5]),
                TypeError::class,
                'a value is null, a bool, an int, a string or a Lunarlight\Yaml\Tree',
            ],
            'an entry that is no list' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Tree => Tree::mapping(['k']),
                TypeError::class,
                'an entry is a list of a key and its value',
            ],
            'an entry of a key alone' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Tree => Tree::mapping([['k']]),
                TypeError::class,
                'an entry is a list of a key and its value',
            ],
            'an entry of more than a key and a value' => [
                static fn(): Tree => Tree::mapping([['k', 1, 2]]),
                TypeError::class,
                'an entry is a list of a key and its value',
            ],
            'an entry whose key is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): Tree => Tree::mapping([[1, 1]]),
                TypeError::class,
                'an entry is a list of a key and its value',
            ],
            'a key that is not UTF-8' => [
                static fn(): Tree => Tree::mapping([["\xFF", 1]]),
                ValueError::class,
                'a key is UTF-8',
            ],
            'a value that nests too deep' => [
                static fn(): Tree => self::nested(257),
                ValueError::class,
                'a value nests at most 256 sequences and mappings deep',
            ],
            'an index below zero to put at' => [
                static function (): mixed {
                    Edit::read('a: 1')->putAt(['b'], -1, 1);

                    return null;
                },
                ValueError::class,
                'an index is a count from 0, not -1',
            ],
            'an index below zero to add at' => [
                static function (): mixed {
                    Edit::read('[]')->insertAt([], -1, 1);

                    return null;
                },
                ValueError::class,
                'an index is a count from 0, not -1',
            ],
            'an index below zero to take out' => [
                static function (): mixed {
                    Edit::read('[1]')->removeAt([], -1);

                    return null;
                },
                ValueError::class,
                'an index is a count from 0, not -1',
            ],
            'a step to take out by that is no string' => [
                static function (): mixed {
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    Edit::read('a: [1]')->removeAt([1], 0);

                    return null;
                },
                TypeError::class,
                'a step is a string',
            ],
        ];
    }

    /**
     * @param Closure(): mixed $edit
     * @param class-string<Throwable> $class
     */
    #[DataProvider('miswritten')]
    public function testAnEditOfWhatIsNoStepOrScalarIsRefusedBeforeTheCrateIsAsked(
        Closure $edit,
        string $class,
        string $message,
    ): void {
        $this->expectException($class);
        $this->expectExceptionMessage($message);
        $edit();
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $classes = [Yaml::class, Edit::class, Document::class, Node::class, Sequence::class, Mapping::class];
        foreach ([...$classes, Key::class, Tree::class, YamlError::class] as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
        $refused = Printing::thrown(static fn(): mixed => new ReflectionMethod(Tree::class, '__construct')->invoke(
            Tree::sequence([]),
        ));
        self::assertSame(
            [Error::class, 'the object is not made: only the extension makes one'],
            [$refused::class, $refused->getMessage()],
        );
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

    /** `error`, explained as the problem `code`, through the interface alone. */
    private static function explained(Explain $error, Code $code): \Lunarlight\Problem\Problem
    {
        return $error->explain($code);
    }

    /** @param Closure(): mixed $call */
    private static function refused(Closure $call): YamlError
    {
        try {
            $call();
        } catch (YamlError $refused) {
            return $refused;
        }

        throw new RuntimeException('it was read');
    }
}
