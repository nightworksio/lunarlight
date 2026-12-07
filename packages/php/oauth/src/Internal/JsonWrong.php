<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Internal;

use RuntimeException;

/**
 * That a text is not JSON, or nests deeper than is read; {@see Json::read()} answers it as null.
 *
 * @internal
 */
final class JsonWrong extends RuntimeException {}
