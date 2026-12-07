<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Doctor\Checked;
use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Status;
use SensitiveParameter;

/**
 * A report as annotations on a GitHub Actions run.
 *
 * @internal
 */
final class Github
{
    public static function of(Report $report): string
    {
        $commands = '';
        foreach ($report->checks() as $checked) {
            $command = match ($checked->finding->status) {
                Status::Fail => 'error',
                Status::Warn => 'warning',
                Status::Skip => 'notice',
                Status::Ok => null,
            };
            if ($command !== null) {
                $properties = self::properties($report->name, $checked);
                $commands .= "::{$command} {$properties}::" . self::data(Message::of($checked)) . "\n";
            }
        }

        return $commands;
    }

    /** The title of the annotation, and where it points, where it points at a file. */
    private static function properties(string $name, Checked $checked): string
    {
        $properties = 'title=' . self::property("{$name}: {$checked->title}");
        $location = $checked->finding->location;
        if ($location !== null) {
            $properties .= ',file=' . self::property($location->file);
            $properties .= $location->line === null ? '' : ",line={$location->line}";
            $properties .= $location->column === null ? '' : ",col={$location->column}";
        }

        return $properties;
    }

    /**
     * Every control character but a tab and the ends of lines, and every format character of
     * Unicode (general category Cf, Unicode 16) a log drops: each can make a line read otherwise
     * than it is, as a bidi override, an isolate, a zero-width character, a tag or a soft hyphen
     * does. They are listed, and not asked of a table, so that every implementation drops exactly
     * the same ones.
     */
    private const string UNPRINTABLE = '/[\x{0}-\x{8}\x{b}\x{c}\x{e}-\x{1f}\x{7f}-\x{9f}\x{ad}\x{600}-\x{605}\x{61c}\x{6dd}\x{70f}\x{890}-\x{891}\x{8e2}\x{180e}\x{200b}-\x{200f}\x{202a}-\x{202e}\x{2060}-\x{2064}\x{2066}-\x{206f}\x{feff}\x{fff9}-\x{fffb}\x{110bd}\x{110cd}\x{13430}-\x{1343f}\x{1bca0}-\x{1bca3}\x{1d173}-\x{1d17a}\x{e0000}-\x{e007f}]/u';

    /**
     * `message` as one command's message: what a log drops is dropped, so that no escape sequence
     * reaches it, a line break would start another command, and `%` begins an escape.
     */
    private static function data(string $message): string
    {
        $printable = (string) preg_replace(self::UNPRINTABLE, '', Utf8::lossy($message));

        return str_replace(['%', "\r", "\n"], ['%25', '%0D', '%0A'], $printable);
    }

    /** `value` as one property of a command: `::` ends the properties and `,` ends each one. */
    private static function property(#[SensitiveParameter] string $value): string
    {
        return str_replace([':', ','], ['%3A', '%2C'], self::data($value));
    }
}
