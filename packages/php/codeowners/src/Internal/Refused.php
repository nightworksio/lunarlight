<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use RuntimeException;

/**
 * That an expression is no regular expression that is read, with what is wrong with it as its
 * message, in Go's words where Go refuses it.
 *
 * @internal
 */
final class Refused extends RuntimeException {}
