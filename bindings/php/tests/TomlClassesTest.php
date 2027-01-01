<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Problem\Code;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Toml\Limits;
use Lunarlight\Toml\Reason;
use Lunarlight\Toml\Spelt;
use Lunarlight\Toml\Toml;
use Lunarlight\Toml\TomlError;
use Lunarlight\Toml\Value;
use Lunarlight\Toml\ValueKind;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * The extension's TOML classes beyond what the vectors ask: the constants, each value made and
 * read back, every edit of a file in place, what a refusal says of where, and what is no argument
 * at all.
 */
final class TomlClassesTest extends TestCase
{
    private const string FILE = "[server]\nport = 80\nname = \"a\"\n";

    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('toml');
        self::assertIsArray($crate['LIMITS']);
        self::assertSame(
            [$crate['DEPTH'], $crate['LIMITS']['bytes'], $crate['LIMITS']['lines']],
            [Toml::MOST_DEPTH, Limits::MOST_BYTES, Limits::MOST_LINES],
        );
        $limits = new Limits();
        self::assertSame([Limits::MOST_BYTES, Limits::MOST_LINES], [$limits->mostBytes(), $limits->mostLines()]);
        $set = $limits->bytes(9)->lines(2);
        self::assertSame([9, 2], [$set->mostBytes(), $set->mostLines()]);
        self::assertSame([Limits::MOST_BYTES, Limits::MOST_LINES], [$limits->mostBytes(), $limits->mostLines()]);
        self::assertSame(
            ['bool', 'integer', 'float', 'offset_date_time', 'local_date_time', 'local_date', 'local_time'],
            array_column(Spelt::cases(), 'value'),
        );
        self::assertSame(
            ['text', 'integer', 'bool', 'list', 'table', 'inline'],
            array_column(ValueKind::cases(), 'value'),
        );
    }

    public function testEachValueIsReadBackAsItWasMade(): void
    {
        $text = Value::text('a');
        $integer = Value::integer(7);
        $flag = Value::bool(true);
        $list = Value::list([$text, $integer]);
        $table = Value::table([['k', $flag]]);
        $inline = Value::inline([['k', $flag]]);
        self::assertSame(
            [
                ValueKind::Text, ValueKind::Integer, ValueKind::Bool, ValueKind::List, ValueKind::Table,
                ValueKind::Inline,
            ],
            [$text->kind, $integer->kind, $flag->kind, $list->kind, $table->kind, $inline->kind],
        );
        self::assertSame(['a', null, null], [$text->said(), $text->number(), $text->flag()]);
        self::assertSame([null, 7, null], [$integer->said(), $integer->number(), $integer->flag()]);
        self::assertSame([null, null, true], [$flag->said(), $flag->number(), $flag->flag()]);
        self::assertSame([[], []], [$text->items(), $text->entries()]);
        self::assertSame(['a', 7], [$list->items()[0]->said(), $list->items()[1]->number()]);
        self::assertSame([], $list->entries());
        foreach ([$table, $inline] as $members) {
            [[$key, $value]] = $members->entries();
            self::assertSame(['k', true, []], [$key, $value->flag(), $members->items()]);
        }
        self::assertTrue($table->equals($inline));
        self::assertTrue($text->equals(Value::text('a')));
        self::assertFalse($text->equals(Value::text('b')));
        self::assertFalse($text->equals($integer));
    }

    public function testAValueNestsOneLevelPastTheBoundAndNoFurther(): void
    {
        $value = Value::text('v');
        for ($depth = 0; $depth <= Toml::MOST_DEPTH; $depth++) {
            $value = Value::list([$value]);
        }
        self::assertSame(ValueKind::List, $value->kind);
        $file = Toml::read("x = 1\n");
        $deep = Printing::thrown(static function () use ($file, $value): void {
            $file->put(['a'], $value);
        });
        self::assertInstanceOf(TomlError::class, $deep);
        self::assertSame([Reason::TooDeep, null], [$deep->reason, $deep->at]);
        $past = Printing::thrown(static fn(): mixed => Value::list([$value]));
        self::assertSame(
            [ValueError::class, 'a value nests at most 81 lists and tables deep'],
            [$past::class, $past->getMessage()],
        );
        $table = Printing::thrown(static fn(): mixed => Value::table([['a', $value]]));
        $inline = Printing::thrown(static fn(): mixed => Value::inline([['a', $value]]));
        self::assertSame([ValueError::class, ValueError::class], [$table::class, $inline::class]);
    }

    public function testAFileIsAskedForWhatItHolds(): void
    {
        $file = Toml::read(self::FILE);
        self::assertSame([self::FILE, self::FILE], [$file->text(), $file->original()]);
        self::assertSame(80, $file->get(['server', 'port'])?->number());
        self::assertSame('a', $file->get(['server', 'name'])?->said());
        self::assertNull($file->get(['client']));
        self::assertSame(['port', 'name'], $file->keys(['server']));
        self::assertNull($file->keys(['server', 'port']));
        $span = $file->span(['server', 'port']);
        self::assertIsArray($span);
        self::assertSame(['start', 'end'], array_keys($span));
        self::assertSame('80', substr(self::FILE, $span['start'], $span['end'] - $span['start']));
        self::assertNull($file->span(['client']));
        self::assertTrue($file->sectioned(['server']));
        self::assertNull($file->sectioned(['client']));
        $settings = $file->settings();
        self::assertSame([['server', 'port'], ['server', 'name']], array_column($settings, 0));
        self::assertSame(80, $settings[0][1]?->number());
        self::assertSame([[['f'], null]], Toml::read("f = 1.5\n")->settings());
        $ports = Toml::read("ports = [1, 2]\n");
        self::assertSame([2, null], [$ports->len(['ports']), $ports->len(['client'])]);
        $file->spelling();
        $misspelt = Printing::thrown(static function (): void {
            Toml::read("a = 012\n")->spelling();
        });
        self::assertInstanceOf(TomlError::class, $misspelt);
        self::assertSame(
            [Reason::Toml, 4, 1, 5],
            [$misspelt->reason, $misspelt->at, $misspelt->fileLine, $misspelt->column],
        );
    }

    public function testAWordIsQuotedReadAndSpelt(): void
    {
        self::assertSame('"a\"b"', Toml::quoted('a"b'));
        self::assertSame(
            [true, 12, null],
            [Toml::bare('true')?->flag(), Toml::bare('12')?->number(), Toml::bare('x')],
        );
        self::assertSame([Spelt::Float, Spelt::LocalDate, null], [
            Toml::spelt('1.5'), Toml::spelt('1979-05-27'), Toml::spelt('x'),
        ]);
    }

    public function testEachEditChangesTheFileInPlace(): void
    {
        $file = Toml::read(self::FILE);
        $file->set(['server', 'port'], Value::integer(81));
        $file->put(['server', 'host'], Value::text('h'));
        $file->insert(['server'], 'tls', Value::bool(true));
        $file->insertAt(['server'], 0, 'first', Value::integer(1));
        $file->remove(['server', 'name']);
        $file->rename(['server', 'port'], 'p');
        $file->comment(['server', 'p'], 'the port');
        self::assertSame(['first', 'p', 'host', 'tls'], $file->keys(['server']));
        self::assertSame([81, 'h', true], [
            $file->get(['server', 'p'])?->number(),
            $file->get(['server', 'host'])?->said(),
            $file->get(['server', 'tls'])?->flag(),
        ]);
        self::assertStringContainsString('# the port', $file->text());
        self::assertSame(self::FILE, $file->original());
        $file->clear(['server']);
        self::assertSame([], $file->keys(['server']));
        $file->push(['ports'], Value::integer(3));
        $file->push(['ports'], Value::integer(4));
        self::assertSame(2, $file->len(['ports']));
    }

    public function testATableIsSplicedFromAFileThatMayBeItself(): void
    {
        $file = Toml::read("[x]\nk = 1\n");
        $file->splice(['y'], $file, ['x']);
        self::assertSame([1, 1], [$file->get(['x', 'k'])?->number(), $file->get(['y', 'k'])?->number()]);
        $other = Toml::read("[z]\nj = 2\n");
        $file->splice(['w'], $other, ['z']);
        self::assertSame(2, $file->get(['w', 'j'])?->number());
    }

    public function testARefusalSaysWhereAndAboutWhichSetting(): void
    {
        $file = Toml::read("\n[t]\n");
        $refused = Printing::thrown(static function () use ($file): void {
            $file->set(['t', 'x', 'y'], Value::integer(1));
        });
        self::assertInstanceOf(TomlError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame(
            [Reason::NoPath, Reason::NoPath, 'no_path', 2, 2, 2, null, ['t', 'x', 'y']],
            [
                $refused->reason, $refused->reason(), $refused->kind(), $refused->at, $refused->fileLine,
                $refused->column, $refused->fix, $refused->path(),
            ],
        );
        self::assertStringContainsString('setting t.x.y: ', $refused->withPath());
        self::assertStringNotContainsString('t.x.y', $refused->getMessage());
        self::assertSame(
            [
                'id' => 'said.joined.at_line',
                'arguments' => [
                    'line' => 2,
                    'column' => 2,
                    'what' => ['id' => 'toml.kind.no_path', 'arguments' => []],
                ],
            ],
            $refused->said(),
        );
        self::assertSame("\n[t]\n", $file->text());
        $code = Code::declare('ACME-1', 422, 'Not read', 'Fix the file.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    public function testAReaderOrAProgramRefusesASetting(): void
    {
        $setting = TomlError::setting("[server]\nport = 80\n", ['server', 'port']);
        self::assertSame(
            [
                Reason::RefusedSetting, 'line 2, column 1: the program refuses the setting',
                'line 2, column 1, setting server.port: the program refuses the setting', ['server', 'port'],
            ],
            [$setting->reason, $setting->getMessage(), $setting->withPath(), $setting->path()],
        );
        self::assertNotNull($setting->fix);
        $refused = TomlError::refused("a = \n", 'invalid string', 4, 5);
        self::assertSame([Reason::Toml, 4, 1], [$refused->reason, $refused->at, $refused->fileLine]);
        $nowhere = TomlError::refused("a = \n", 'invalid string');
        self::assertSame(
            [Reason::Toml, null, null, null],
            [$nowhere->reason, $nowhere->at, $nowhere->fileLine, $nowhere->column],
        );
        self::assertSame(Reason::DuplicateKey, TomlError::refused("a = 1\na = 2\n", 'duplicate key', 6, 7)->reason);
    }

    /** @return array<string, array{Closure(): mixed, Reason}> */
    public static function refused(): array
    {
        $file = static fn(): Toml => Toml::read(self::FILE);

        return [
            'a file past its bytes' => [
                static fn(): mixed => Toml::read(self::FILE, new Limits()->bytes(2)), Reason::TooLarge,
            ],
            'a file past its lines' => [
                static fn(): mixed => Toml::read(self::FILE, new Limits()->lines(1)), Reason::TooManyLines,
            ],
            'no TOML' => [static fn(): mixed => Toml::read('a = '), Reason::Toml],
            'a key set twice' => [static fn(): mixed => Toml::read("a = 1\na = 2\n"), Reason::DuplicateKey],
            'a value set where there is none' => [
                static function () use ($file): void {
                    $file()->set(['client'], Value::bool(true));
                },
                Reason::NoPath,
            ],
            'a key inserted twice' => [
                static function () use ($file): void {
                    $file()->insert(['server'], 'port', Value::bool(true));
                },
                Reason::KeyExists,
            ],
            'a key renamed to one the table has' => [
                static function () use ($file): void {
                    $file()->rename(['server', 'port'], 'name');
                },
                Reason::KeyExists,
            ],
            'a key into a value' => [
                static function () use ($file): void {
                    $file()->put(['server', 'port', 'x'], Value::bool(true));
                },
                Reason::Mismatch,
            ],
            'a value that is not there removed' => [
                static function () use ($file): void {
                    $file()->remove(['client']);
                },
                Reason::NoPath,
            ],
            'a value that is no table cleared' => [
                static function () use ($file): void {
                    $file()->clear(['server', 'port']);
                },
                Reason::Mismatch,
            ],
            'an item pushed to no array' => [
                static function () use ($file): void {
                    $file()->push(['server', 'port'], Value::bool(true));
                },
                Reason::Mismatch,
            ],
            'a comment above nothing' => [
                static function () use ($file): void {
                    $file()->comment(['client'], 'x');
                },
                Reason::NoPath,
            ],
            'a key inserted past the members' => [
                static function () use ($file): void {
                    $file()->insertAt(['server'], 9, 'k', Value::bool(true));
                },
                Reason::NoPath,
            ],
            'a table spliced from none' => [
                static function () use ($file): void {
                    $file()->splice(['x'], $file(), ['client']);
                },
                Reason::NoSource,
            ],
            'a table spliced from a value' => [
                static function () use ($file): void {
                    $file()->splice(['x'], $file(), ['server', 'port']);
                },
                Reason::SourceMismatch,
            ],
        ];
    }

    #[DataProvider('refused')]
    public function testWhatIsRefusedChangesNothingAndSaysWhy(Closure $call, Reason $reason): void
    {
        $refused = Printing::thrown($call);
        self::assertInstanceOf(TomlError::class, $refused);
        self::assertSame([$reason, $reason->value], [$refused->reason, $refused->kind()]);
    }

    /** @return array<string, array{Closure(): mixed, class-string<Throwable>, ?string}> */
    public static function wrong(): array
    {
        $file = static fn(): Toml => Toml::read(self::FILE);

        return [
            'an index below zero' => [
                static function () use ($file): void {
                    $file()->insertAt(['server'], -1, 'k', Value::bool(true));
                },
                ValueError::class,
                'an index is a count from 0, not -1',
            ],
            'a limit below zero' => [
                static fn(): mixed => new Limits()->bytes(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
            'lines below zero' => [
                static fn(): mixed => new Limits()->lines(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
            'a start below zero' => [
                static fn(): mixed => TomlError::refused('', 'x', -1, 0),
                ValueError::class,
                'a start is a count from 0, not -1',
            ],
            'an end below zero' => [
                static fn(): mixed => TomlError::refused('', 'x', 0, -1),
                ValueError::class,
                'an end is a count from 0, not -1',
            ],
            'an item that is no value' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Value::list(['x']), TypeError::class, 'an item is a Lunarlight\Toml\Value',
            ],
            'an entry of no value' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Value::table([['a']]),
                TypeError::class,
                'an entry is a list of a key and a Lunarlight\Toml\Value',
            ],
            'an entry whose key is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Value::inline([[1, Value::bool(true)]]),
                TypeError::class,
                'an entry is a list of a key and a Lunarlight\Toml\Value',
            ],
            'an entry that is no list' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Value::table(['a']),
                TypeError::class,
                'an entry is a list of a key and a Lunarlight\Toml\Value',
            ],
            'a step that is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => $file()->get([1]),
                TypeError::class,
                'Invalid value given for argument `path`.',
            ],
        ];
    }

    /** @param class-string<Throwable> $class */
    #[DataProvider('wrong')]
    public function testWhatIsNoArgumentIsRefused(Closure $call, string $class, ?string $said): void
    {
        $refused = Printing::thrown($call);
        self::assertSame($class, $refused::class);
        if ($said !== null) {
            self::assertSame($said, $refused->getMessage());
        }
    }
}
