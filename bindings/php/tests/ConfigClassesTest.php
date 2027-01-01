<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Config\ConfigError;
use Lunarlight\Config\Dotenv;
use Lunarlight\Config\Format;
use Lunarlight\Config\Ini;
use Lunarlight\Config\IniKind;
use Lunarlight\Config\IniValue;
use Lunarlight\Config\Limits;
use Lunarlight\Config\Marker;
use Lunarlight\Config\Path;
use Lunarlight\Config\Php;
use Lunarlight\Config\PhpKind;
use Lunarlight\Config\PhpValue;
use Lunarlight\Config\Regions;
use Lunarlight\Config\Standing;
use Lunarlight\Problem\Code;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * The extension's config classes beyond what the vectors ask: files edited as an application edits
 * them, what each kind of value is, where a refusal is, and what is no value at all.
 */
final class ConfigClassesTest extends TestCase
{
    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('config');
        self::assertSame(['bytes' => Limits::MOST_BYTES, 'lines' => Limits::MOST_LINES], $crate['LIMITS']);
        self::assertSame(['depth' => Php::MOST_DEPTH], $crate['PHP']);
        $own = new Limits();
        self::assertSame([Limits::MOST_BYTES, Limits::MOST_LINES], [$own->mostBytes(), $own->mostLines()]);
        $set = $own->bytes(1)->lines(2);
        self::assertSame([1, 2], [$set->mostBytes(), $set->mostLines()]);
    }

    public function testAnEnvironmentFileKeepsItsCommentsWhereAValueIsSet(): void
    {
        $file = Dotenv::read("# The shop\nAPP_ENV=local # or production\nAPP_KEY='a\$b'\nURL=http://\${HOST}\n");
        $file->set('APP_ENV', 'production');
        $file->put('MAIL_FROM', 'Shop <shop@acme.example>');
        self::assertSame(
            "# The shop\nAPP_ENV=production # or production\nAPP_KEY='a\$b'\nURL=http://\${HOST}\n"
                . "MAIL_FROM=\"Shop <shop@acme.example>\"\n",
            $file->text(),
        );
        self::assertSame(['APP_ENV', 'APP_KEY', 'URL', 'MAIL_FROM'], $file->keys());
        self::assertSame(['a$b', false], [$file->get('APP_KEY')?->text(), $file->get('APP_KEY')?->refers]);
        self::assertTrue($file->get('URL')?->refers);
        self::assertFalse($file->get('URL')?->inherits);
        self::assertNull($file->get('NONE'));
        self::assertTrue(Dotenv::read("TOKEN\n")->get('TOKEN')?->inherits);
        self::assertSame(['APP_ENV', 'production'], [$file->settings()[0][0], $file->settings()[0][1]->text()]);
    }

    public function testAnEditThatIsRefusedChangesNothing(): void
    {
        $file = Dotenv::read("A=1\nB=2\n");
        $refused = Printing::thrown(static function () use ($file): void {
            $file->rename('A', 'B');
        });
        self::assertInstanceOf(ConfigError::class, $refused);
        self::assertSame(['key_exists', 4, 2, 1], [
            $refused->reason, $refused->at, $refused->fileLine, $refused->column,
        ]);
        self::assertSame("A=1\nB=2\n", $file->text());
        $file->remove('A');
        $file->insert('C', '3');
        self::assertSame("B=2\nC=3\n", $file->text());
        $twice = Dotenv::read("A=1\nA=2\n");
        $twice->removeLast('A');
        self::assertSame(["A=1\n", '1'], [$twice->text(), $twice->get('A')?->text()]);
    }

    /** @return array<string, array{IniValue, IniKind, ?string, int, list<int>}> */
    public static function values(): array
    {
        return [
            'text' => [IniValue::text('a'), IniKind::Text, 'a', 0, []],
            'a list' => [IniValue::list([IniValue::text('a'), IniValue::invalid()]), IniKind::List, null, 2, []],
            'bytes' => [IniValue::bytes("\xff\0"), IniKind::Bytes, "\xff\0", 0, []],
            'a rectangle' => [IniValue::rect(1, -2, 3, 4), IniKind::Rect, null, 0, [1, -2, 3, 4]],
            'a size' => [IniValue::size(3, 4), IniKind::Size, null, 0, [3, 4]],
            'a point' => [IniValue::point(1, 2), IniKind::Point, null, 0, [1, 2]],
            'no value' => [IniValue::invalid(), IniKind::Invalid, null, 0, []],
            'a stream kept' => [IniValue::kept('@Variant(x)'), IniKind::Kept, '@Variant(x)', 0, []],
        ];
    }

    /** @param list<int> $numbers */
    #[DataProvider('values')]
    public function testAnIniValueSaysWhatItsKindHolds(
        IniValue $value,
        IniKind $kind,
        ?string $said,
        int $items,
        array $numbers,
    ): void {
        self::assertSame($kind, $value->kind);
        self::assertSame($said, $value->said());
        self::assertCount($items, $value->items());
        self::assertSame($numbers, $value->numbers());
    }

    public function testAnIniFileIsEditedInItsSection(): void
    {
        $file = Ini::read("top=1\n[Window]\nsize=@Size(8 6)\n");
        $file->set('Window', 'size', IniValue::size(16, 9));
        $file->put(null, 'top', IniValue::text('2'));
        $file->insert('Window', 'open', IniValue::text('true'));
        $file->rename('Window', 'open', 'shown');
        self::assertSame("top=2\n[Window]\nsize=@Size(16 9)\nshown=true\n", $file->text());
        self::assertSame(['Window'], $file->sections());
        self::assertSame([16, 9], $file->get('Window', 'size')?->numbers());
        [$section, $key, $value] = $file->settings()[0];
        self::assertSame([null, 'top', '2'], [$section, $key, $value->said()]);
        $file->remove('Window', 'shown');
        self::assertNull($file->get('Window', 'shown'));
    }

    public function testAPhpFileIsEditedAndNeverRun(): void
    {
        $file = Php::read("<?php\n\nreturn [\n    'name' => env('APP_NAME'),\n    'locale' => 'en',\n];\n");
        self::assertSame(PhpKind::Expression, $file->get(['name'])?->kind);
        self::assertSame([], $file->get(['name'])->entries());
        self::assertNull($file->get(['name'])->said());
        $file->set(['locale'], PhpValue::text('nl'));
        $file->insert([], 'fallback', PhpValue::text('en'));
        self::assertSame(
            "<?php\n\nreturn [\n    'name' => env('APP_NAME'),\n    'locale' => 'nl',\n    'fallback' => 'en',\n];\n",
            $file->text(),
        );
        self::assertStringContainsString("'locale' => 'en'", $file->original());
        $entries = $file->get([])?->entries() ?? [];
        self::assertSame(['name', 'locale', 'fallback'], array_column($entries, 0));
        self::assertSame('nl', $entries[1][1]->said());
        $refused = Printing::thrown(static function () use ($file): void {
            $file->set(['locale'], PhpValue::expression());
        });
        self::assertInstanceOf(ConfigError::class, $refused);
        self::assertSame('php_expression', $refused->reason);
        self::assertSame(PhpKind::Array, PhpValue::array([[null, PhpValue::text('a')]])->kind);
    }

    public function testAPhpValueIsMadeAsDeepAsAFileMayNestAndNoDeeper(): void
    {
        $value = PhpValue::text('v');
        for ($level = 1; $level < Php::MOST_DEPTH; $level++) {
            $value = PhpValue::array([['k', $value]]);
        }
        // A value written under a key is one array deeper than its own.
        $file = Php::read('<?php return [];');
        $file->insert([], 'k', $value);
        self::assertSame('v', $file->get(array_fill(0, Php::MOST_DEPTH, 'k'))?->said());
        $deepest = PhpValue::array([['k', $value]]);
        self::assertSame(PhpKind::Array, $deepest->kind);
        $refused = Printing::thrown(static fn(): mixed => PhpValue::array([['k', $deepest]]));
        self::assertInstanceOf(ConfigError::class, $refused);
        self::assertSame(['too_deep', null, null], [$refused->reason, $refused->at, $refused->path()]);
        self::assertTrue($refused->isBound());
        $refused = Printing::thrown(static function () use ($deepest): void {
            Php::read('<?php return [];')->insert([], 'k', $deepest);
        });
        self::assertInstanceOf(ConfigError::class, $refused);
        self::assertSame(['too_deep', ['k']], [$refused->reason, $refused->path()]);
    }

    public function testAValueIsSetAtAPathInAnyFormat(): void
    {
        self::assertSame(['server', 'auth.token'], Path::dotted('server.auth\.token'));
        $file = "[server]\nport = 80 # the proxy's\n";
        self::assertSame('80', Path::get(Format::Toml, $file, ['server', 'port']));
        self::assertSame(
            "{\"debug\": \"off\"}\n",
            Path::set(Format::Json, "{\"debug\": \"on\"}\n", ['debug'], 'off'),
        );
        self::assertNull(Path::get(Format::Yaml, "a: 1\n", ['b']));
    }

    public function testARegionIsPutIntoAFileOthersOwnAndTakenOut(): void
    {
        $regions = new Regions('# >>> app: ', '# <<< app: ');
        $wired = $regions->put("other: settings\n", 'proxy', "route: /app\n");
        self::assertSame("route: /app\n", $regions->within($wired, 'proxy'));
        self::assertSame("other: settings\n", $regions->without($wired, 'proxy'));
        self::assertSame(['proxy'], $regions->owners($wired));
        self::assertSame(
            ['# >>> app: proxy', '# <<< app: proxy'],
            [$regions->opening('proxy'), $regions->closing('proxy')],
        );
        $refused = Printing::thrown(static fn(): mixed => new Regions('# app', '# app'));
        self::assertInstanceOf(ConfigError::class, $refused);
        self::assertSame('marks', $refused->reason);
    }

    public function testAFileSomebodyChangedIsToldFromOneNobodyDid(): void
    {
        $marker = new Marker('# app wrote this; sha256 ');
        $written = $marker->mark("a: 1\n");
        $ours = $marker->check($written);
        self::assertSame([Standing::Ours, "a: 1\n"], [$ours->standing, $ours->rest()]);
        $changed = $marker->check($written . "b: 2\n");
        self::assertSame([Standing::Changed, null], [$changed->standing, $changed->rest()]);
        self::assertSame(Standing::Unmarked, $marker->check("a: 1\n")->standing);
    }

    /** What a refusal is about is behind a method: neither its message nor a dump names a setting. */
    public function testARefusalNamesItsSettingToWhoeverAsks(): void
    {
        $refused = Printing::thrown(static fn(): mixed => Path::get(Format::Dotenv, '', ['A', 'B']));
        self::assertInstanceOf(ConfigError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame(['path', null, null, null, null], [
            $refused->reason, $refused->at, $refused->fileLine, $refused->column, $refused->fix,
        ]);
        self::assertSame(['A', 'B'], $refused->path());
        self::assertFalse($refused->isBound());
        self::assertSame('the format cannot name the path', $refused->getMessage());
        self::assertSame(['id' => 'config.kind.path', 'arguments' => []], $refused->said());
        self::assertSame('setting A.B: the format cannot name the path', $refused->withPath());
        $code = Code::declare('CONF-1', 422, 'No setting', 'Correct the file.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    /** @return array<string, array{Closure(): mixed, class-string<Throwable>, string}> */
    public static function wrong(): array
    {
        $entry = 'an entry is a key or null, and a PhpValue';

        return [
            'an item that is no value' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => IniValue::list(['a']),
                TypeError::class,
                'an IniValue was expected',
            ],
            'an entry that is no list' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => PhpValue::array(['a']),
                TypeError::class,
                $entry,
            ],
            'an entry with no value' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => PhpValue::array([['a']]),
                TypeError::class,
                $entry,
            ],
            'an entry whose key is a number' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => PhpValue::array([[1, PhpValue::text('a')]]),
                TypeError::class,
                $entry,
            ],
            'a number past 32 bits' => [
                static fn(): mixed => IniValue::point(0, 1 << 32),
                ValueError::class,
                'a number of an INI value has 32 bits',
            ],
            'an index below none' => [
                static function (): void {
                    Php::read('<?php return [];')->insertAt([], -1, 'a', PhpValue::text('b'));
                },
                ValueError::class,
                'an index is a count from 0, not -1',
            ],
            'a limit below none' => [
                static fn(): mixed => new Limits()->lines(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
        ];
    }

    /** @param class-string<Throwable> $class */
    #[DataProvider('wrong')]
    public function testWhatIsNoValueIsRefused(Closure $call, string $class, string $said): void
    {
        $refused = Printing::thrown($call);
        self::assertSame([$class, $said], [$refused::class, $refused->getMessage()]);
    }
}
