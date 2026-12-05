<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

/** One way an index may not take the place of the published one. */
enum Reason: string
{
    /** The code was published and is gone. Somebody still searches for it. */
    case Removed = 'removed';

    /** The code was retired and is raised again. */
    case Revived = 'revived';

    /**
     * Neither the title nor the docs of the code are what they were, so it reads as another
     * problem. Either may be reworded, one at a time.
     */
    case Reused = 'reused';

    /** The code is declared more than once. */
    case Twice = 'twice';

    /** What is declared about the code does not explain it. */
    case Unexplained = 'unexplained';
}
