<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Doctor\Checked;
use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Status;
use Lunarlight\Http\Percent;
use SensitiveParameter;

/**
 * A report as one SARIF 2.1.0 log, for code scanning.
 *
 * @internal
 */
final class Sarif
{
    /** The schema a log names, the one OASIS publishes for SARIF 2.1.0. */
    private const string SCHEMA
        = 'https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json';

    /** The base every file of a log is written from: the root of what the doctor looks at. */
    private const string ROOT = '%SRCROOT%';

    public static function of(
        Report $report,
        #[SensitiveParameter]
        ?string $unplaced,
        #[SensitiveParameter]
        ?string $root,
        bool $pretty,
    ): string {
        $rules = [];
        $indexes = [];
        $results = [];
        $fingerprints = Fingerprint::of($report);
        foreach ($report->checks() as $at => $checked) {
            $index = $indexes[$checked->id] ??= \count($rules);
            if ($index === \count($rules)) {
                $rules[] = ['id' => $checked->id, 'shortDescription' => ['text' => $checked->title]];
            }
            [$kind, $level] = match ($checked->finding->status) {
                Status::Fail => ['fail', 'error'],
                Status::Warn => ['fail', 'warning'],
                Status::Skip => ['open', 'none'],
                Status::Ok => [null, null],
            };
            if ($kind !== null) {
                $place = self::place($checked, $unplaced);
                $results[] = [
                    'ruleId' => $checked->id,
                    'ruleIndex' => $index,
                    'kind' => $kind,
                    'level' => $level,
                    'message' => ['text' => strtr(Message::of($checked), ['\\' => '\\\\', '[' => '\\[', ']' => '\\]'])],
                    ...$place === null ? [] : ['locations' => [$place]],
                    'partialFingerprints' => ['primaryLocationLineHash' => $fingerprints[$at]],
                ];
            }
        }

        return Json::encoded([
            '$schema' => self::SCHEMA,
            'version' => '2.1.0',
            'runs' => [[
                'tool' => ['driver' => ['name' => $report->name, 'rules' => $rules]],
                'originalUriBaseIds' => [self::ROOT => [
                    ...$root === null ? [] : ['uri' => self::rooted($root)],
                    'description' => [
                        'text' => 'The root of what the doctor looks at, which every file is written from.',
                    ],
                ]],
                'columnKind' => 'unicodeCodePoints',
                'results' => $results,
            ]],
        ], $pretty);
    }

    /**
     * Where the result of `checked` is: where its finding points, or the whole of `unplaced`, or
     * nowhere.
     *
     * @return array<string, mixed>|null
     */
    private static function place(Checked $checked, #[SensitiveParameter] ?string $unplaced): ?array
    {
        $location = $checked->finding->location;
        $file = $location->file ?? $unplaced;
        if ($file === null) {
            return null;
        }
        $line = $location?->line;
        $column = $location?->column;
        $region = $line === null ? [] : ['region' => [
            'startLine' => $line,
            ...$column === null ? [] : ['startColumn' => $column],
        ]];

        return ['physicalLocation' => [
            'artifactLocation' => ['uri' => self::uri($file), 'uriBaseId' => self::ROOT],
            ...$region,
        ]];
    }

    /**
     * The absolute `directory`, written with `/` or `\`, as the `file://` URI a file is resolved
     * against: each part as a file is written, with a drive's `:` kept, and a `/` at the end.
     */
    private static function rooted(#[SensitiveParameter] string $directory): string
    {
        $path = trim(str_replace('\\', '/', $directory), '/');

        return $path === '' ? 'file:///' : 'file:///' . Percent::encode(Utf8::lossy($path), '/:') . '/';
    }

    /** `file` as a URI reference: every byte outside RFC 3986's unreserved characters and `/` as `%XX`. */
    private static function uri(#[SensitiveParameter] string $file): string
    {
        return Percent::encode(Utf8::lossy($file), '/');
    }
}
