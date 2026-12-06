<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Doctor\Report;
use SensitiveParameter;

/**
 * What a finding is known by from one run to the next, in the SARIF log and the Code Quality
 * report alike.
 *
 * A service that keeps findings across runs tells a finding it has seen from a new one by its
 * fingerprint, so it is made of what the finding is: the doctor's name, the check's id, the file
 * it points at and what it found (`what`), and how many checks before it in the report said the
 * same with that id about that file, so that each fingerprint of a report is its own. The line is
 * left out: a line added above a setting moves it and does not make its finding another.
 *
 * The parts are written as netstrings (`<length>:<bytes>,`, the length in bytes of UTF-8), so no
 * two lists of parts are written the same way, and the fingerprint is the SHA-256 of what they
 * make, as 64 lower-case hex digits. A finding that points at no file has the empty file. The
 * Rust crate and the TypeScript package make the same fingerprint.
 *
 * @internal
 */
final class Fingerprint
{
    /** What the parts begin with, so that no other digest of the same parts is taken for one. */
    private const string TAG = 'lunarlight-doctor/fingerprint/1';

    /** @return list<string> the fingerprint of each check of `report`, in its order */
    public static function of(Report $report): array
    {
        $seen = [];
        $fingerprints = [];
        foreach ($report->checks() as $checked) {
            $file = $checked->finding->location->file ?? '';
            $what = $checked->finding->what;
            $key = json_encode(
                [Utf8::lossy($checked->id), Utf8::lossy($file), Utf8::lossy($what)],
                JSON_THROW_ON_ERROR,
            );
            $occurrence = $seen[$key] ?? 0;
            $seen[$key] = $occurrence + 1;
            $fingerprints[] = self::digest(
                [self::TAG, $report->name, $checked->id, $file, $what, (string) $occurrence],
            );
        }

        return $fingerprints;
    }

    /** @param list<string> $parts */
    private static function digest(#[SensitiveParameter] array $parts): string
    {
        $written = '';
        foreach ($parts as $part) {
            $part = Utf8::lossy($part);
            $written .= \strlen($part) . ":{$part},";
        }

        return hash('sha256', $written);
    }
}
