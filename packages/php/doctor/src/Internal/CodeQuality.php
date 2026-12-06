<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Doctor\Report;
use Lunarlight\Doctor\Status;
use SensitiveParameter;

/**
 * A report as the JSON of GitLab's Code Quality report.
 *
 * @internal
 */
final class CodeQuality
{
    public static function of(Report $report, #[SensitiveParameter] ?string $unplaced, bool $pretty): string
    {
        $issues = [];
        $fingerprints = Fingerprint::of($report);
        foreach ($report->checks() as $at => $checked) {
            $finding = $checked->finding;
            $severity = match ($finding->status) {
                Status::Fail => 'major',
                Status::Warn => 'minor',
                Status::Skip => 'info',
                Status::Ok => null,
            };
            $path = $finding->location->file ?? $unplaced;
            if ($severity !== null && $path !== null) {
                $issues[] = [
                    'description' => Message::of($checked),
                    'check_name' => $checked->id,
                    'fingerprint' => $fingerprints[$at],
                    'severity' => $severity,
                    'location' => ['path' => $path, 'lines' => ['begin' => $finding->location->line ?? 1]],
                ];
            }
        }

        return Json::encoded($issues, $pretty);
    }
}
