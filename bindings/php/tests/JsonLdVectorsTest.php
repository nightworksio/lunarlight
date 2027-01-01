<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Json\JsonError;
use Lunarlight\Json\Limits as JsonLimits;
use Lunarlight\JsonLd\Block;
use Lunarlight\JsonLd\Duration;
use Lunarlight\JsonLd\DurationError;
use Lunarlight\JsonLd\Limits;
use Lunarlight\JsonLd\Node;
use Lunarlight\JsonLd\Options;
use Lunarlight\JsonLd\Page;
use Lunarlight\JsonLd\Script;
use Lunarlight\JsonLd\Skipped;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/jsonld/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its directories, `read/`, `is/`, `duration/read/`,
 * `duration/write/` and `script/`; the shapes are written at the head of
 * `crates/lunarlight-jsonld/tests/vectors.rs`.
 */
final class JsonLdVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'jsonld';

    /** How many digits a part of a second is written in, a nanosecond the last of them. */
    private const int PLACES = 9;

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        try {
            return ['ok' => match (true) {
                str_starts_with($case, 'read/') => self::read($input),
                str_starts_with($case, 'is/') => self::is($input),
                str_starts_with($case, 'duration/read/') => self::duration($input),
                str_starts_with($case, 'duration/write/') => self::written($input),
                str_starts_with($case, 'script/') => self::script($input),
                default => throw new RuntimeException("no kind of case {$case}"),
            }];
        } catch (DurationError|JsonError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** The options of the vector, each it leaves out the crate's own. */
    private static function options(Input $input): Options
    {
        $set = $input->object('options');
        $limits = new Limits();
        if ($set->has('page_bytes')) {
            $limits = $limits->pageBytes($set->number('page_bytes'));
        }
        if ($set->has('html_depth')) {
            $limits = $limits->htmlDepth($set->number('html_depth'));
        }
        if ($set->has('depth')) {
            $limits = $limits->depth($set->number('depth'));
        }
        if ($set->has('json')) {
            $limits = $limits->json(self::json($set->object('json')));
        }
        $options = new Options()->limits($limits);
        if ($set->has('vocabularies')) {
            $options = $options->vocabularies($set->texts('vocabularies'));
        }

        return $options;
    }

    /** The JSON limits `limits` names, both of them. */
    private static function json(Input $limits): JsonLimits
    {
        return new JsonLimits()->bytes($limits->number('bytes'))->depth($limits->number('depth'));
    }

    /**
     * The blocks of the vector's page, those skipped, where reading it stopped, and its nodes.
     *
     * @return array<string, mixed>
     */
    private static function read(Input $input): array
    {
        $page = Page::read($input->text('html'), self::options($input));
        $stop = $page->stop;

        return [
            'blocks' => array_map(
                static fn(Block $block): array => ['span' => [$block->start, $block->end], 'text' => $block->text()],
                $page->blocks,
            ),
            'skipped' => array_map(
                static fn(Skipped $skipped): array => [
                    'block' => $skipped->block,
                    'error' => $skipped->kind(),
                    'at' => $skipped->at,
                ],
                $page->skipped(),
            ),
            'stop' => $stop === null ? null : [
                'error' => $stop->kind(),
                'at' => $stop->at,
                'line' => $stop->pageLine,
                ...($stop->limit === null ? [] : ['limit' => $stop->limit]),
            ],
            'nodes' => array_map(
                static fn(Node $node): array => [
                    'block' => $node->block,
                    'depth' => $node->depth,
                    'path' => $node->path(),
                    'types' => $node->types(),
                ],
                $page->nodes(),
            ),
        ];
    }

    /**
     * Where each node of the vector's page of the type it names is.
     *
     * @return list<array<string, mixed>>
     */
    private static function is(Input $input): array
    {
        $name = $input->text('name');
        $nodes = array_filter(
            Page::read($input->text('html'), self::options($input))->nodes(),
            static fn(Node $node): bool => $node->is($name),
        );

        return array_values(array_map(
            static fn(Node $node): array => ['block' => $node->block, 'path' => $node->path()],
            $nodes,
        ));
    }

    /** The nanoseconds the vector's duration says, in decimal, which PHP's integers do not all hold. */
    private static function duration(Input $input): string
    {
        $read = Duration::read($input->text('text'));
        if ($read->seconds === 0) {
            return (string) $read->nanoseconds;
        }

        return $read->seconds . str_pad((string) $read->nanoseconds, self::PLACES, '0', STR_PAD_LEFT);
    }

    /** The vector's nanoseconds, in decimal, written as a duration. */
    private static function written(Input $input): string
    {
        $nanoseconds = $input->text('nanoseconds');
        if (preg_match('/^[0-9]+$/', $nanoseconds) !== 1) {
            throw new RuntimeException("{$nanoseconds} is no count of nanoseconds");
        }
        $seconds = \strlen($nanoseconds) > self::PLACES ? substr($nanoseconds, 0, -self::PLACES) : '0';
        $part = substr($nanoseconds, -self::PLACES);

        return new Duration((int) $seconds, (int) $part)->write();
    }

    /**
     * The vector's JSON as a script's text and as its element.
     *
     * @return array<string, string>
     */
    private static function script(Input $input): array
    {
        $json = $input->text('json');
        $limits = $input->has('limits') ? self::json($input->object('limits')) : null;

        return ['text' => Script::text($json, $limits), 'element' => Script::element($json, $limits)];
    }
}
