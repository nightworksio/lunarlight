<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

/**
 * How the proof is written where it is.
 *
 * @internal
 */
enum Carried
{
    /** One, after a prefix. */
    case Whole;

    /**
     * One, after a prefix, in the scheme's header, or in its other one where the delivery carries no
     * first: two vendors that sign alike, each in a header of its own name.
     */
    case Either;

    /**
     * One or more, each after a prefix, in as many copies of the header or separated by commas:
     * HTTP says the two are the same.
     */
    case Several;

    /**
     * One or more, separated by spaces, each after its version. The ones of another version are
     * passed over.
     */
    case Labelled;

    /**
     * `t=<time>,<label>=<signature>`, the label the scheme's prefix, with further signatures of the
     * label while a key is replaced. Every other entry is passed over, as vendors ask.
     */
    case Stamped;

    /** `<time>;<signature>`. */
    case Paired;

    /** A field of the body, which is JSON, and no header. */
    case Field;
}
