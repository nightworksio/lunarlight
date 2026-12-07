<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use RuntimeException;

/**
 * That an expression compiles to more than its limit, which stops its compiling at once.
 *
 * @internal
 */
final class TooBig extends RuntimeException {}
