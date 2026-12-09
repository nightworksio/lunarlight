<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Doctor\Checked;
use Lunarlight\Doctor\Evidence;
use SensitiveParameter;

/**
 * What a finding says to a CI, one sentence or one piece of evidence to a line: its `what`,
 * `means` and `todo`, and then each piece of evidence as its name and its value, each credential
 * in it redacted. An annotation, a SARIF result and a Code Quality issue each say this.
 *
 * @internal
 */
final class Message
{
    public static function of(Checked $checked): string
    {
        $finding = $checked->finding;
        $said = Lists::filter(
            [$finding->what, $finding->means, $finding->todo],
            static fn(#[SensitiveParameter] ?string $said): bool => $said !== null,
        );
        $seen = array_map(
            static fn(Evidence $evidence): string => "{$evidence->name}: {$evidence->printed()}",
            $finding->evidence,
        );

        return implode("\n", [...$said, ...$seen]);
    }
}
