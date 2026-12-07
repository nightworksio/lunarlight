<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/**
 * What a flow asks for after an answer: a {@see Send} of another request, or {@see Done}, with what
 * it found.
 *
 * @template-covariant T
 */
interface Step {}
