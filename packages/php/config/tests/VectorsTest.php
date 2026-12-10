<?php

declare(strict_types=1);

namespace Lunarlight\Config\Tests;

use Lunarlight\Config\ConfigError;
use Lunarlight\Config\Dotenv;
use Lunarlight\Config\Format;
use Lunarlight\Config\Ini;
use Lunarlight\Config\IniValue;
use Lunarlight\Config\Limits;
use Lunarlight\Config\Marker;
use Lunarlight\Config\Path;
use Lunarlight\Config\Regions;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;
use stdClass;

/**
 * Each vector of `vectors/config/`, answered as the Rust crate's `tests/vectors.rs` describes them:
 * the first two directories of its case say what is asked.
 *
 * The cases of `where/`, an error's column and the key path of its setting, are passed over: PHP
 * reaches them through the extension alone, and this package, which the extension replaces, does
 * not answer them.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'config';

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(
            Vector::paths(self::COMPONENT),
            static fn(string $case): bool => !str_starts_with($case, 'where/'),
            ARRAY_FILTER_USE_KEY,
        );
    }

    /** The first two directories of the case being answered. */
    private string $kind = '';

    #[DataProvider('vectors')]
    #[Override]
    public function testTheVectorIsAnswered(string $path): void
    {
        $case = substr($path, \strlen(Files::repository('vectors/config/')));
        $this->kind = implode('/', \array_slice(explode('/', $case), 0, 2));
        $vector = Vector::read($path);

        self::assertSame(Vector::json($vector->expect), Vector::json($this->answer($vector->input)));
        self::assertSame([], $vector->input->unread(), 'the runner does not know how to read all of it');
    }

    #[Override]
    protected function answer(Input $input): array
    {
        $limits = new Limits();
        if ($input->has('limits')) {
            $bounds = $input->object('limits');
            $limits = $limits->yaml(new \Lunarlight\Yaml\Options(tags: $bounds->any('tags') === true));
            if ($bounds->has('bytes')) {
                $limits = $limits->bytes($bounds->number('bytes'));
            }
            if ($bounds->has('lines')) {
                $limits = $limits->lines($bounds->number('lines'));
            }
        }
        try {
            return ['ok' => $this->answered($input, $limits)];
        } catch (ConfigError $error) {
            return ['ok' => ['error' => $error->kind, 'at' => $error->at, 'line' => $error->textLine]];
        }
    }

    /** @throws ConfigError */
    private function answered(Input $input, Limits $limits): mixed
    {
        [$format, $how] = explode('/', $this->kind);

        return match ($format) {
            'dotenv' => self::dotenv($how, $input, $limits),
            'ini' => self::ini($how, $input, $limits),
            'path' => self::path($how, $input, $limits),
            'region' => self::region($how, $input, $limits),
            'ours' => self::ours($how, $input),
            default => throw new RuntimeException("no kind of case {$this->kind}"),
        };
    }

    /** @throws ConfigError */
    private static function dotenv(string $how, Input $input, Limits $limits): mixed
    {
        $file = Dotenv::read($input->text('text'), $limits);
        switch ($how) {
            case 'read':
                return ['settings' => array_map(
                    static fn(array $setting): array => [
                        'key' => $setting[0],
                        'value' => $setting[1]->text(),
                        'refers' => $setting[1]->refers,
                    ],
                    $file->settings(),
                )];
            case 'set':
                $file->set($input->text('key'), $input->text('value'));

                return $file->text();
            default:
                $removed = $file->remove($input->text('key'));

                return ['text' => $file->text(), 'removed' => $removed];
        }
    }

    /** @throws ConfigError */
    private static function ini(string $how, Input $input, Limits $limits): mixed
    {
        $file = Ini::read($input->text('text'), $limits);
        switch ($how) {
            case 'read':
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
            case 'set':
                [$section, $key] = [$input->maybe('section'), $input->text('key')];
                $typed = $input->any('typed');
                $value = $typed === null ? IniValue::text($input->text('value')) : self::typed($typed);
                $file->setValue($section, $key, $value);

                return $file->text();
            default:
                $removed = $file->remove($input->maybe('section'), $input->text('key'));

                return ['text' => $file->text(), 'removed' => $removed];
        }
    }

    /** An INI value, as a vector writes one. */
    private static function shown(IniValue $value): mixed
    {
        return match ($value->kind) {
            'text', 'kept' => [$value->kind => $value->said()],
            'list' => ['list' => array_map(self::shown(...), $value->items())],
            'bytes' => ['bytes_hex' => bin2hex($value->said() ?? '')],
            'invalid' => ['invalid' => true],
            default => [$value->kind => $value->numbers()],
        };
    }

    /** The INI value a vector writes. */
    private static function typed(mixed $json): IniValue
    {
        if (!$json instanceof stdClass) {
            throw new RuntimeException('a value is an object');
        }
        $fields = (array) $json;
        $kind = (string) array_key_first($fields);
        $held = $fields[$kind];
        // A vector's U+0000 reaches PHP as the character that stands for it.
        $said = \is_string($held) ? str_replace(Vector::NUL, "\0", $held) : '';
        $numbers = \is_array($held) ? array_values(array_filter($held, \is_int(...))) : [];

        return match ($kind) {
            'text' => IniValue::text($said),
            'kept' => IniValue::kept($said),
            'bytes_hex' => IniValue::bytes((string) hex2bin($said)),
            'list' => IniValue::list(array_map(self::typed(...), \is_array($held) ? array_values($held) : [])),
            'rect' => IniValue::rect(...$numbers),
            'size' => IniValue::size(...$numbers),
            'point' => IniValue::point(...$numbers),
            default => IniValue::invalid(),
        };
    }

    /** @throws ConfigError */
    private static function path(string $how, Input $input, Limits $limits): mixed
    {
        if ($how === 'dotted') {
            return Path::dotted($input->text('path'));
        }
        $format = Format::from($input->text('format'));
        $path = $input->texts('path');

        return $how === 'get'
            ? Path::get($format, $input->text('text'), $path, $limits)
            : Path::set($format, $input->text('text'), $path, $input->text('value'), $limits);
    }

    /** @throws ConfigError */
    private static function region(string $how, Input $input, Limits $limits): mixed
    {
        [$opens, $closes, $note] = [$input->text('opens'), $input->text('closes'), $input->maybe('note')];
        $text = $input->text('text');
        $owner = $input->maybe('owner') ?? '';
        $more = $input->maybe($how === 'carried' ? 'desired' : 'body') ?? '';
        $regions = new Regions($opens, $closes, $note ?? '', $limits);

        return match ($how) {
            'put' => $regions->put($text, $owner, $more),
            'within' => $regions->within($text, $owner),
            'without' => $regions->without($text, $owner),
            'carried' => $regions->carried($text, $more),
            'owners' => ['owners' => $regions->owners($text), 'holds' => $regions->holds($text)],
            default => throw new RuntimeException("no kind of region case {$how}"),
        };
    }

    /** @throws ConfigError */
    private static function ours(string $how, Input $input): mixed
    {
        [$prefix, $text] = [$input->text('prefix'), $input->text('text')];
        $marker = new Marker($prefix);
        if ($how === 'mark') {
            return $marker->mark($text);
        }
        $standing = $marker->check($text);

        return $standing->standing === 'ours'
            ? ['standing' => 'ours', 'rest' => $standing->rest()]
            : ['standing' => $standing->standing];
    }
}
