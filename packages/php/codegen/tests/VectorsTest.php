<?php

declare(strict_types=1);

namespace Lunarlight\Codegen\Tests;

use Lunarlight\Codegen\Casing;
use Lunarlight\Codegen\Indent;
use Lunarlight\Codegen\Language;
use Lunarlight\Codegen\Place;
use Lunarlight\Codegen\Quote;
use Lunarlight\Codegen\Style;
use Lunarlight\Codegen\Writer;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use RuntimeException;

/**
 * Every vector of `vectors/codegen/`, whose shapes are written at the head of
 * `crates/lunarlight-codegen/tests/vectors.rs`. A case's kind is told by its first directory.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'codegen';

    /** Each call a step of a `writer/` case may make. */
    private const array STEPS = ['line', 'open', 'close', 'doc', 'module_doc', 'comment', 'blank', 'indent', 'dedent'];

    #[Override]
    protected function answer(Input $input): array
    {
        return ['ok' => match ($this->kind()) {
            'words' => ['words' => Casing::words($input->text('text'))],
            'casing' => self::cased($input->text('text')),
            'reserved' => ['words' => self::language($input)->reserved(Place::from($input->text('place')))],
            'unreserved' => self::unreserved($input),
            'identifier' => ['name' => self::language($input)->identifier(
                $input->text('text'),
                Casing::from($input->text('casing')),
                Place::from($input->text('place')),
            )],
            'literal' => ['literal' => self::language($input)->literal($input->text('text'), new Style(
                Quote::from($input->maybe('quote') ?? 'double'),
                $input->any('ascii') === true,
            ))],
            'writer' => ['text' => self::written($input)],
            default => throw new RuntimeException("no kind of case {$this->kind()}"),
        }];
    }

    /** A step that is no call of the writer's, or two calls, is refused rather than taken as another. */
    public function testAStepOfAnotherKindIsRefused(): void
    {
        foreach (['{"undo": ""}', '{"line": "a", "dedent": ""}', '{}'] as $step) {
            try {
                self::written(Input::of('writer', json_decode(
                    '{"language": "rust", "steps": [' . $step . ']}',
                    false,
                    512,
                    \JSON_THROW_ON_ERROR,
                )));
                self::fail("{$step} is taken");
            } catch (RuntimeException $refused) {
                self::assertStringStartsWith('a step is one call of line, open', $refused->getMessage());
            }
        }
    }

    /** The first directory of the case this test runs, which says what kind of case it is. */
    private function kind(): string
    {
        $path = $this->providedData()[0] ?? null;
        $below = substr(\is_string($path) ? $path : '', \strlen(Files::repository('vectors/codegen')) + 1);

        return explode('/', $below)[0];
    }

    private static function language(Input $input): Language
    {
        return Language::from($input->text('language'));
    }

    /** @return array<string, string> */
    private static function cased(string $text): array
    {
        $cased = [];
        foreach (Casing::cases() as $casing) {
            $cased[$casing->value] = $casing->of($text);
        }

        return $cased;
    }

    /** @return array<string, mixed> */
    private static function unreserved(Input $input): array
    {
        $language = self::language($input);
        $place = Place::from($input->text('place'));
        $word = $input->text('word');

        return ['reserved' => $language->isReserved($word, $place), 'name' => $language->unreserved($word, $place)];
    }

    private static function written(Input $input): string
    {
        $indent = null;
        if ($input->has('indent')) {
            $indent = $input->any('indent') === 'tab'
                ? Indent::tab()
                : Indent::spaces($input->object('indent')->number('spaces'));
        }
        $writer = new Writer(self::language($input), $indent);
        foreach ($input->objects('steps') as $step) {
            $calls = array_values(array_filter(self::STEPS, $step->has(...)));
            if (\count($calls) !== 1) {
                throw new RuntimeException('a step is one call of ' . implode(', ', self::STEPS));
            }
            $text = $step->maybe($calls[0]) ?? '';
            match ($calls[0]) {
                'line' => $writer->line($text),
                'open' => $writer->open($text),
                'close' => $writer->close($text),
                'doc' => $writer->doc($text),
                'module_doc' => $writer->moduleDoc($text),
                'comment' => $writer->comment($text),
                'blank' => $writer->blank(),
                'indent' => $writer->indent(),
                'dedent' => $writer->dedent(),
            };
        }

        return $writer->text();
    }
}
