<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Doctor\Checked;
use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Status;
use Lunarlight\Shown\Shown;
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
     * Unicode a log drops ({@see Shown::FORMAT}): each can make a line read otherwise than it is,
     * as a bidi override, an isolate, a zero-width character, a tag or a soft hyphen does. The
     * list is the one a value is shown by, so that what a report's text shows as an escape no
     * annotation lets through.
     */
    private const string UNPRINTABLE = '/[\x{0}-\x{8}\x{b}\x{c}\x{e}-\x{1f}\x{7f}-\x{9f}' . Shown::FORMAT . ']/u';

    /**
     * `message` as one command's message: what a log drops is dropped, so that no escape sequence
     * reaches it, a line break would start another command, and `%` begins an escape.
     */
    private static function data(string $message): string
    {
        $printable = Pcre::replaced(self::UNPRINTABLE, '', Utf8::lossy($message));

        return str_replace(['%', "\r", "\n"], ['%25', '%0D', '%0A'], $printable);
    }

    /** `value` as one property of a command: `::` ends the properties and `,` ends each one. */
    private static function property(#[SensitiveParameter] string $value): string
    {
        return str_replace([':', ','], ['%3A', '%2C'], self::data($value));
    }
}
