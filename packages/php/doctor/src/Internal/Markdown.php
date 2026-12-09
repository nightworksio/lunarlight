<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Doctor\Checked;
use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Status;
use Lunarlight\Shown\Shown;
use SensitiveParameter;

/**
 * A report as GitHub Flavored Markdown, for the summary of a CI step.
 *
 * @internal
 */
final class Markdown
{
    /** Each character Markdown or HTML would read as syntax, and the reference that shows it. */
    private const array REFERENCES = [
        '&' => '&amp;',
        '<' => '&lt;',
        '>' => '&gt;',
        '!' => '&#33;',
        '#' => '&#35;',
        '$' => '&#36;',
        '*' => '&#42;',
        ':' => '&#58;',
        '@' => '&#64;',
        '[' => '&#91;',
        '\\' => '&#92;',
        ']' => '&#93;',
        '_' => '&#95;',
        '`' => '&#96;',
        '|' => '&#124;',
        '~' => '&#126;',
    ];

    /** The dot after `www`, in any case, which GitHub makes a link of. */
    private const string WWW = '/(?<=www)\./i';

    public static function of(Report $report, int $within): string
    {
        $head = \sprintf(
            "## %s: %s\n\n%d failed, %d warned, %d ok, %d skipped\n",
            self::inert($report->name),
            $report->status()->value,
            $report->count(Status::Fail),
            $report->count(Status::Warn),
            $report->count(Status::Ok),
            $report->count(Status::Skip),
        );
        $sections = [];
        foreach ([Status::Fail, Status::Warn, Status::Skip, Status::Ok] as $status) {
            foreach ($report->checks() as $checked) {
                if ($checked->finding->status === $status) {
                    $sections[] = self::section($checked);
                }
            }
        }
        $total = \count($sections);
        $sizes = [\strlen($head)];
        foreach ($sections as $section) {
            $sizes[] = $sizes[\count($sizes) - 1] + \strlen($section);
        }
        for ($kept = $total; $kept >= 0; --$kept) {
            $left = $total - $kept;
            $omitted = $left === 0 ? '' : "\nLeft out to fit in {$within} bytes: {$left} of {$total} checks.\n";
            if ($sizes[$kept] + \strlen($omitted) <= $within) {
                return $head . implode('', \array_slice($sections, 0, $kept)) . $omitted;
            }
        }

        return '';
    }

    /** The section of one check: its status and title, then what it found. */
    private static function section(Checked $checked): string
    {
        $finding = $checked->finding;
        $section = \sprintf(
            "\n### %s: %s\n\n- id: <code>%s</code>\n- what: %s\n",
            $finding->status->value,
            self::inert($checked->title),
            self::inert($checked->id),
            self::inert($finding->what),
        );
        $section .= $finding->means === null ? '' : '- means: ' . self::inert($finding->means) . "\n";
        $section .= $finding->todo === null ? '' : '- todo: ' . self::inert($finding->todo) . "\n";
        $section .= $finding->location === null
            ? ''
            : '- at: <code>' . self::inert((string) $finding->location) . "</code>\n";
        $section .= $finding->evidence === [] ? '' : "- evidence:\n";
        foreach ($finding->evidence as $evidence) {
            $section .= '  - <code>' . self::inert($evidence->name) . '</code>: ' . self::inert($evidence->printed())
                . "\n";
        }

        return $section;
    }

    /**
     * `text` as Markdown that shows it and does nothing else: its lines joined by `<br>`, each as
     * {@see Shown::lines()} writes it, with every character Markdown or HTML would read as syntax
     * written as its reference, and the dot of `www.` too.
     */
    private static function inert(#[SensitiveParameter] string $text): string
    {
        $lines = Lists::map(
            static fn(
                #[SensitiveParameter]
                string $line,
            ): string => Pcre::replaced(self::WWW, '&#46;', strtr($line, self::REFERENCES)),
            explode("\n", Shown::lines($text)),
        );

        return implode('<br>', $lines);
    }
}
