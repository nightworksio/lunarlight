<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Shown;
use Lunarlight\Doctor\Status;
use SensitiveParameter;

/**
 * A report as lines for a person to read.
 *
 * @internal
 */
final class Text
{
    /** What a line begins with when it continues the value of the line above. */
    private const string CONTINUED = '  | ';

    public static function of(Report $report): string
    {
        $text = '';
        foreach ($report->checks() as $checked) {
            $finding = $checked->finding;
            $text .= self::lines(self::tag($finding->status), "{$checked->id}: {$checked->title}");
            $text .= self::lines('  what:  ', $finding->what);
            $text .= $finding->means === null ? '' : self::lines('  means: ', $finding->means);
            $text .= $finding->todo === null ? '' : self::lines('  todo:  ', $finding->todo);
            $text .= $finding->location === null ? '' : self::lines('  at:    ', (string) $finding->location);
            foreach ($finding->evidence as $evidence) {
                $text .= self::lines('  - ', "{$evidence->name}: {$evidence->printed()}");
            }
        }
        $counted = \sprintf(
            '%s: %d failed, %d warned, %d ok, %d skipped',
            $report->name,
            $report->count(Status::Fail),
            $report->count(Status::Warn),
            $report->count(Status::Ok),
            $report->count(Status::Skip),
        );

        return $text . self::lines(self::tag($report->status()), $counted);
    }

    /** `status` as a line begins with it, padded so what follows lines up. */
    private static function tag(Status $status): string
    {
        return str_pad("[{$status->value}]", 7);
    }

    /**
     * `text` after `lead`, each further line of it after {@see Text::CONTINUED}, and every control
     * and invisible character in it as its escape, as {@see Shown::lines()} writes it. Every line
     * break of what that writes is one of the text's own, so each is followed by the lead of a line
     * that continues a value.
     */
    private static function lines(#[SensitiveParameter] string $lead, #[SensitiveParameter] string $text): string
    {
        return $lead . str_replace("\n", "\n" . self::CONTINUED, Shown::lines($text)) . "\n";
    }
}
