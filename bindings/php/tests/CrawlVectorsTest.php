<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Crawl\Entry;
use Lunarlight\Crawl\Grouping;
use Lunarlight\Crawl\Limits;
use Lunarlight\Crawl\Robots;
use Lunarlight\Crawl\Sitemap;
use Lunarlight\Crawl\SitemapError;
use Lunarlight\Crawl\WriteError;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/crawl/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its directories, `robots/`, `sitemap/read/` and
 * `sitemap/write/`; the shapes are written at the head of `crates/lunarlight-crawl/tests/vectors.rs`.
 */
final class CrawlVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'crawl';

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        try {
            return ['ok' => match (true) {
                str_starts_with($case, 'robots/') => self::robots($input),
                str_starts_with($case, 'sitemap/read/') => self::read($input),
                str_starts_with($case, 'sitemap/write/') => self::write($input),
                default => throw new RuntimeException("no kind of case {$case}"),
            }];
        } catch (SitemapError $refused) {
            // An error of the XML is at a byte each reader says for itself, so its line is not
            // compared.
            return $refused->kind() === 'xml'
                ? ['error' => $refused->kind()]
                : ['error' => $refused->kind(), 'line' => $refused->sitemapLine];
        } catch (WriteError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** The limits of the vector, each left out as the crate's default. */
    private static function limits(Input $input): Limits
    {
        $set = $input->object('limits');
        $bound = static fn(string $name, int $otherwise): int => $set->has($name) ? $set->number($name) : $otherwise;

        return new Limits()
            ->bytes($bound('bytes', Limits::MOST_BYTES))
            ->rules($bound('rules', Limits::MOST_RULES))
            ->ruleBytes($bound('rule_bytes', Limits::MOST_RULE_BYTES))
            ->wildcards($bound('wildcards', Limits::MOST_WILDCARDS))
            ->pathBytes($bound('path_bytes', Limits::MOST_PATH_BYTES))
            ->steps($bound('steps', Limits::MOST_STEPS))
            ->sitemapBytes($bound('sitemap_bytes', Limits::MOST_SITEMAP_BYTES))
            ->entries($bound('entries', Limits::MOST_ENTRIES));
    }

    /**
     * What the robots.txt of the vector, answered with its status, says of each path for its crawler.
     *
     * @return array<string, mixed>
     */
    private static function robots(Input $input): array
    {
        $text = $input->text('text');
        $limits = self::limits($input);
        $status = $input->has('status') ? $input->any('status') : 200;
        $robots = match (true) {
            $status === null => Robots::unreachable(),
            \is_int($status) => Robots::answered($status, $text, $limits),
            default => throw new RuntimeException('a status is a number or null'),
        };
        $grouping = Grouping::from($input->maybe('grouping') ?? 'named');
        $agent = $robots->agent($input->text('agent'), $grouping);
        $verdicts = [];
        foreach ($input->texts('paths') as $path) {
            $verdict = $agent->check($path);
            $rule = $verdict->rule;
            $verdicts[] = [
                'path' => $path,
                'allowed' => $verdict->allowed,
                'by' => $verdict->by->value,
                'rule' => $rule === null ? null : [
                    'allow' => $rule->allows,
                    'pattern' => $rule->pattern,
                    'line' => $rule->line,
                ],
            ];
        }

        return [
            'availability' => $robots->availability->value,
            'cut' => $robots->cut,
            'skipped' => $robots->skipped,
            'sitemaps' => $robots->sitemaps,
            'named' => $agent->named,
            'crawl_delay_ms' => $agent->crawlDelay,
            'verdicts' => $verdicts,
        ];
    }

    /**
     * The sitemap of the vector's bytes, read within its limits.
     *
     * @return array<string, mixed>
     */
    private static function read(Input $input): array
    {
        $text = $input->maybe('text');
        $base64 = $input->maybe('base64');
        if (($text === null) === ($base64 === null)) {
            throw new RuntimeException('a sitemap is a text or base64, one of them');
        }
        $bytes = $text ?? base64_decode((string) $base64, true);
        if ($bytes === false) {
            throw new RuntimeException((string) $base64 . ' is no base64');
        }
        $sitemap = Sitemap::read($bytes, self::limits($input));
        $url = $input->maybe('url');

        return [
            'index' => $sitemap->isIndex,
            'skipped' => $sitemap->skipped,
            'entries' => array_map(
                static fn(Entry $entry): array => [
                    'loc' => $entry->loc,
                    'lastmod' => $entry->lastmod,
                    'changefreq' => $entry->changefreq,
                    'priority' => $entry->priority,
                    'images' => $entry->images,
                    ...($url === null ? [] : ['within' => $sitemap->within($url, $entry)]),
                ],
                $sitemap->entries,
            ),
        ];
    }

    /** The text of the sitemap or index the vector's entries make. */
    private static function write(Input $input): string
    {
        $index = $input->any('index') ?? false;
        if (!\is_bool($index)) {
            throw new RuntimeException('index is a flag');
        }
        $entries = array_map(static function (Input $written): Entry {
            $entry = new Entry($written->text('loc'));
            $lastmod = $written->maybe('lastmod');
            $changefreq = $written->maybe('changefreq');
            $priority = $written->maybe('priority');
            $entry = $lastmod === null ? $entry : $entry->withLastmod($lastmod);
            $entry = $changefreq === null ? $entry : $entry->withChangefreq($changefreq);
            $entry = $priority === null ? $entry : $entry->withPriority($priority);
            foreach ($written->texts('images') as $image) {
                $entry = $entry->withImage($image);
            }

            return $entry;
        }, $input->objects('entries'));

        return ($index ? Sitemap::index($entries) : Sitemap::urls($entries))->write();
    }
}
