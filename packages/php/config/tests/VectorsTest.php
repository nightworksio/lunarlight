<?php

declare(strict_types=1);

namespace Lunarlight\Config\Tests;

use Lunarlight\Config\ConfigError;
use Lunarlight\Config\Dotenv;
use Lunarlight\Config\Format;
use Lunarlight\Config\Ini;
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

/**
 * Each vector of `vectors/config/`, answered as the Rust crate's `tests/vectors.rs` describes them:
 * the first two directories of its case say what is asked.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'config';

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
            $limits = new Limits(
                $bounds->has('bytes') ? $bounds->number('bytes') : Limits::BYTES,
                $bounds->has('lines') ? $bounds->number('lines') : Limits::LINES,
                new \Lunarlight\Yaml\Limits(tags: $bounds->any('tags') === true),
            );
        }
        try {
            return ['ok' => $this->answered($input, $limits)];
        } catch (ConfigError $error) {
            return ['error' => $error->kind];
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
            'region' => self::region($how, $input),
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
                            'value' => $setting[2],
                        ],
                        $file->settings(),
                    ),
                ];
            case 'set':
                $file->set($input->maybe('section'), $input->text('key'), $input->text('value'));

                return $file->text();
            default:
                $removed = $file->remove($input->maybe('section'), $input->text('key'));

                return ['text' => $file->text(), 'removed' => $removed];
        }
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
    private static function region(string $how, Input $input): mixed
    {
        [$opens, $closes, $note] = [$input->text('opens'), $input->text('closes'), $input->maybe('note')];
        $text = $input->text('text');
        $owner = $input->maybe('owner') ?? '';
        $more = $input->maybe($how === 'carried' ? 'desired' : 'body') ?? '';
        $regions = new Regions($opens, $closes, $note ?? '');

        return match ($how) {
            'put' => $regions->put($text, $owner, $more),
            'within' => $regions->within($text, $owner),
            'without' => $regions->without($text, $owner),
            'carried' => $regions->carried($text, $more),
            default => ['owners' => $regions->owners($text), 'holds' => $regions->holds($text)],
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
