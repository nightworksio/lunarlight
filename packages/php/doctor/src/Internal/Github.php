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

    /** `message` as one command's message: a line break would start another command, and `%` begins an escape. */
    private static function data(string $message): string
    {
        return str_replace(['%', "\r", "\n"], ['%25', '%0D', '%0A'], Utf8::lossy($message));
    }

    /** `value` as one property of a command: `::` ends the properties and `,` ends each one. */
    private static function property(#[SensitiveParameter] string $value): string
    {
        return str_replace([':', ','], ['%3A', '%2C'], self::data($value));
    }
}
