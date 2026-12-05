<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

/**
 * An error that turns into the problem its reader sees.
 *
 * The code is the caller's, because a component's error arises in many projects and each has
 * its own codes. A caller that gives different failures different codes asks the error which
 * one it is first.
 */
interface Explain
{
    /** This error, explained, as the problem `code`. */
    public function explain(Code $code): Problem;
}
