<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Exception;

/**
 * Why a document cannot be read, and where: the CAMT reader words it as the package's refusal, so
 * this one is never seen outside it.
 *
 * @internal
 */
final class XmlRefusal extends Exception
{
    /**
     * @param string $kind `doctype`, `entity`, `too_deep`, `no_root` or `malformed`
     * @param int $at the byte of the text where what is refused starts
     */
    public function __construct(public readonly string $kind, public readonly int $at)
    {
        parent::__construct("the XML is refused as {$kind} at {$at}");
    }
}
