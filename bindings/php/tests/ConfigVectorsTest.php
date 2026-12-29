<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Config\ConfigError;
use Lunarlight\Config\Dotenv;
use Lunarlight\Config\DotenvValue;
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
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Lunarlight\Yaml\Options;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Every vector under `vectors/config/`, answered by the extension's classes. What each kind of case
 * holds is at the head of `crates/lunarlight-config/tests/vectors.rs`. A case of `where/` asks for a
 * refusal, with its column and the key path of its setting.
 */
final class ConfigVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'config';

    /** The kind of the vector being answered: `dotenv/put`, or `where/dotenv/put`. */
    private string $kind = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $directories = Vector::kindOf(self::COMPONENT, $path) === 'where' ? 3 : 2;
        $this->kind = implode('/', \array_slice(explode('/', (string) $this->dataName()), 0, $directories));
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $asked = explode('/', $this->kind);
        $where = $asked[0] === 'where';
        [$format, $how] = $where ? \array_slice($asked, 1) : $asked;
        try {
            $answer = self::answered($format, $how, $input);
        } catch (ConfigError $refused) {
            $answer = ['error' => $refused->kind, 'at' => $refused->at, 'line' => $refused->fileLine];
            $answer = $where ? [...$answer, 'column' => $refused->column, 'path' => $refused->path()] : $answer;
            $answer = $refused->fix === null ? $answer : [...$answer, 'fix' => $refused->fix];

            return ['ok' => $answer];
        }
        self::assertFalse($where, 'a case of where/ asks for a refusal');

        return ['ok' => $answer];
    }

    private static function answered(string $format, string $how, Input $input): mixed
    {
        return match ($format) {
            'dotenv' => self::dotenv($how, $input),
            'ini' => self::ini($how, $input),
            'path' => self::path($how, $input),
            'php' => self::php($how, $input),
            'region' => self::region($how, $input),
            'ours' => self::ours($how, $input),
            default => throw new RuntimeException("{$format} is no kind of case config answers"),
        };
    }

    /** The limits a vector sets, each the reader's own where it is left out. */
    private static function limits(Input $input): Limits
    {
        $given = $input->object('limits');
        $limits = new Limits()->yaml(new Options()->tags($given->any('tags') === true));
        $limits = $given->has('bytes') ? $limits->bytes($given->number('bytes')) : $limits;

        return $given->has('lines') ? $limits->lines($given->number('lines')) : $limits;
    }

    private static function dotenv(string $how, Input $input): mixed
    {
        $file = Dotenv::read($input->text('text'), self::limits($input));
        if ($how === 'read') {
            return ['settings' => array_map(self::setting(...), $file->settings())];
        }
        $key = $input->text('key');
        match ($how) {
            'set' => $file->set($key, $input->text('value')),
            'put' => $file->put($key, $input->text('value')),
            'insert' => $file->insert($key, $input->text('value')),
            'remove' => $file->remove($key),
            'rename' => $file->rename($key, $input->text('to')),
            default => throw new RuntimeException("{$how} is no kind of .env case"),
        };

        return $file->text();
    }

    /**
     * @param array{string, DotenvValue} $setting
     *
     * @return array{key: string, value: string, refers: bool}
     */
    private static function setting(array $setting): array
    {
        return ['key' => $setting[0], 'value' => $setting[1]->text(), 'refers' => $setting[1]->refers];
    }

    private static function ini(string $how, Input $input): mixed
    {
        $file = Ini::read($input->text('text'), self::limits($input));
        if ($how === 'read') {
            return [
                'sections' => $file->sections(),
                'settings' => array_map(
                    static fn(array $setting): array => [
                        'section' => $setting[0],
                        'key' => $setting[1],
                        'value' => self::shown($setting[2]),
                    ],
                    $file->settings(),
                ),
            ];
        }
        [$section, $key] = [$input->maybe('section'), $input->text('key')];
        $value = static fn(): IniValue => $input->has('typed')
            ? self::typed($input->object('typed'))
            : IniValue::text($input->text('value'));
        match ($how) {
            'set' => $file->set($section, $key, $value()),
            'put' => $file->put($section, $key, $value()),
            'insert' => $file->insert($section, $key, $value()),
            'remove' => $file->remove($section, $key),
            'rename' => $file->rename($section, $key, $input->text('to')),
            default => throw new RuntimeException("{$how} is no kind of INI case"),
        };

        return $file->text();
    }

    /** @return array<string, mixed> an INI value as a vector writes one */
    private static function shown(IniValue $value): array
    {
        return match ($value->kind) {
            IniKind::Text, IniKind::Kept => [$value->kind->value => $value->said()],
            IniKind::Bytes => ['bytes_hex' => bin2hex((string) $value->said())],
            IniKind::List => ['list' => array_map(self::shown(...), $value->items())],
            IniKind::Invalid => ['invalid' => true],
            default => [$value->kind->value => $value->numbers()],
        };
    }

    /** The INI value a vector writes. */
    private static function typed(Input $typed): IniValue
    {
        $numbers = static fn(string $kind): array => array_map(
            static fn(mixed $number): int => \is_int($number) ? $number : throw new RuntimeException('no number'),
            $typed->list($kind),
        );

        return match (true) {
            $typed->has('text') => IniValue::text($typed->text('text')),
            $typed->has('kept') => IniValue::kept($typed->text('kept')),
            $typed->has('bytes_hex') => IniValue::bytes((string) hex2bin($typed->text('bytes_hex'))),
            $typed->has('list') => IniValue::list(array_map(self::typed(...), $typed->objects('list'))),
            $typed->has('rect') => IniValue::rect(...$numbers('rect')),
            $typed->has('size') => IniValue::size(...$numbers('size')),
            $typed->has('point') => IniValue::point(...$numbers('point')),
            $typed->any('invalid') === true => IniValue::invalid(),
            default => throw new RuntimeException('no INI value'),
        };
    }

    private static function path(string $how, Input $input): mixed
    {
        if ($how === 'dotted') {
            return Path::dotted($input->text('path'));
        }
        $format = Format::from($input->text('format'));
        [$text, $path, $limits] = [$input->text('text'), $input->texts('path'), self::limits($input)];

        return $how === 'get'
            ? Path::get($format, $text, $path, $limits)
            : Path::set($format, $text, $path, $input->text('value'), $limits);
    }

    private static function php(string $how, Input $input): mixed
    {
        $file = Php::read($input->text('text'), self::limits($input));
        $path = $input->texts('path');
        if ($how === 'get') {
            $value = $file->get($path);

            return $value === null ? null : self::phpShown($value);
        }
        match ($how) {
            'set' => $file->set($path, self::phpTyped($input->object('typed'))),
            'put' => $file->put($path, self::phpTyped($input->object('typed'))),
            'insert' => $file->insert($path, $input->text('key'), self::phpTyped($input->object('typed'))),
            'insert_at' => $file->insertAt(
                $path,
                $input->number('index'),
                $input->text('key'),
                self::phpTyped($input->object('typed')),
            ),
            'remove' => $file->remove($path),
            'rename' => $file->rename($path, $input->text('key')),
            default => throw new RuntimeException("{$how} is no kind of PHP case"),
        };

        return $file->text();
    }

    /** @return array<string, mixed> a PHP value as a vector writes one */
    private static function phpShown(PhpValue $value): array
    {
        return match ($value->kind) {
            PhpKind::Text => ['text' => $value->said()],
            PhpKind::Array => ['array' => array_map(
                static fn(array $entry): array => ['key' => $entry[0], 'value' => self::phpShown($entry[1])],
                $value->entries(),
            )],
            PhpKind::Expression => ['expression' => true],
        };
    }

    /** The PHP value a vector writes. */
    private static function phpTyped(Input $typed): PhpValue
    {
        return match (true) {
            $typed->has('text') => PhpValue::text($typed->text('text')),
            $typed->has('array') => PhpValue::array(array_map(
                static fn(Input $entry): array => [
                    $entry->maybe('key'),
                    self::phpTyped($entry->object('value')),
                ],
                $typed->objects('array'),
            )),
            $typed->any('expression') === true => PhpValue::expression(),
            default => throw new RuntimeException('no PHP value'),
        };
    }

    private static function region(string $how, Input $input): mixed
    {
        $regions = new Regions(
            $input->text('opens'),
            $input->text('closes'),
            $input->maybe('note'),
            self::limits($input),
        );
        $text = $input->text('text');

        return match ($how) {
            'put' => $regions->put($text, $input->text('owner'), $input->text('body')),
            'within' => $regions->within($text, $input->text('owner')),
            'without' => $regions->without($text, $input->text('owner')),
            'carried' => $regions->carried($text, $input->text('desired')),
            'owners' => ['owners' => $regions->owners($text), 'holds' => $regions->holds($text)],
            default => throw new RuntimeException("{$how} is no kind of region case"),
        };
    }

    private static function ours(string $how, Input $input): mixed
    {
        $marker = new Marker($input->text('prefix'));
        if ($how === 'mark') {
            return $marker->mark($input->text('text'));
        }
        $checked = $marker->check($input->text('text'));
        $answer = ['standing' => $checked->standing->value];

        return $checked->rest() === null ? $answer : [...$answer, 'rest' => $checked->rest()];
    }
}
