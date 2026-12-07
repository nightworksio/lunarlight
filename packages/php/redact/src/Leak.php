<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use RuntimeException;

/**
 * Why a text is not {@see Checked}: the {@see Gate} found a secret in it.
 *
 * It says neither which nor where, so that passing it on tells nobody what the secret is.
 */
final class Leak extends RuntimeException
{
    /** The kind of the error, in `snake_case`: the name it has in every language. */
    public const string KIND = 'leak';

    public function __construct()
    {
        parent::__construct('the text holds a known secret');
    }
}
