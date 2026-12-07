<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use RuntimeException;

/**
 * Why a text is not YAML, and where the scanner or the parser stopped. The reader turns it into a
 * {@see \Lunarlight\Yaml\YamlError} of {@see \Lunarlight\Yaml\Reason::Syntax}, so its words never
 * reach a caller.
 *
 * @internal
 */
final class ScanError extends RuntimeException
{
    public function __construct(public readonly Marker $mark, string $message)
    {
        parent::__construct($message);
    }
}
