<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Doctor\Report;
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

    /**
     * The control characters, and the characters that show as nothing and still change what a
     * reader sees: the format characters of Unicode that have no mark of their own, and the two
     * separators that end a line without being a line feed. The list is written out, and not
     * asked of a table of Unicode, so every implementation escapes exactly the same ones.
     */
    public const string ESCAPED = '/[\x{0}-\x{1f}\x{7f}-\x{9f}'
        . '\x{ad}\x{61c}\x{180e}\x{200b}-\x{200f}\x{2028}-\x{202e}\x{2060}-\x{206f}\x{feff}\x{fff9}-\x{fffb}'
        . '\x{13430}-\x{1343f}\x{1bca0}-\x{1bca3}\x{1d173}-\x{1d17a}\x{e0000}-\x{e007f}]/u';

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
     * `text` after `lead`, each further line of it after {@see Text::CONTINUED}, and every
     * character of {@see Text::ESCAPED} in it as its escape. A line ends at a line feed, and a
     * carriage return before it belongs to the ending.
     */
    private static function lines(#[SensitiveParameter] string $lead, #[SensitiveParameter] string $text): string
    {
        $lines = '';
        foreach (explode("\n", Utf8::valid($text)) as $line) {
            $line = str_ends_with($line, "\r") ? substr($line, 0, -1) : $line;
            $lines .= $lead . preg_replace_callback(self::ESCAPED, self::escape(...), $line) . "\n";
            $lead = self::CONTINUED;
        }

        return $lines;
    }

    /** @param array<int|string, string> $character */
    private static function escape(#[SensitiveParameter] array $character): string
    {
        return match ($character[0]) {
            "\t" => '\t',
            "\r" => '\r',
            default => \sprintf('\u{%x}', Utf8::ord($character[0])),
        };
    }
}
