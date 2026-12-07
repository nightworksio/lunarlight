<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

/** Why a line is skipped, by the name it has in every language. */
enum Skip: string
{
    /** The line is longer than its limits allow. */
    case TooLong = 'too_long';
    /** The line names more owners than its limits allow. */
    case TooManyOwners = 'too_many_owners';
    /** GitHub: the pattern starts with `!`, which GitHub does not read. */
    case Negated = 'negated';
    /** GitHub: the pattern starts with `\#`, which GitHub does not read as an escaped `#`. */
    case EscapedComment = 'escaped_comment';
    /** GitHub: the pattern holds `[`, and GitHub reads no class. */
    case Bracket = 'class';
    /** GitHub: the pattern holds `\`, and GitHub reads no escape. */
    case Escape = 'escape';
    /** GitHub: the pattern names no path, as `/` alone does, or holds an empty segment, `//`. */
    case NoPath = 'no_path';
    /**
     * GitHub: a word after the pattern is no `@login`, `@org/team` or email address, and GitHub
     * skips the whole line.
     */
    case NotAnOwner = 'not_an_owner';
    /** Forgejo: the line names no owner Forgejo reads, and Forgejo skips a rule with none. */
    case NoOwner = 'no_owner';
    /**
     * GitLab: the line opens a section heading with `[` or `^[` and never closes it, so GitLab
     * reads it as nothing, and the entries after it belong to the section before it.
     */
    case UnclosedHeading = 'unclosed_heading';
    /** GitLab: a later entry of the same section writes the same pattern, and GitLab keeps only the last. */
    case Replaced = 'replaced';
    /** Forgejo: the pattern is no regular expression this reader compiles, as Go reads one. */
    case Regex = 'regex';
    /** Forgejo: the expression compiles to more than its limits allow. */
    case Compiled = 'compiled';
    /** The pattern, read as a glob, is longer than a glob holds. */
    case PatternTooLong = 'pattern_too_long';
    /**
     * Forgejo: the line is 64 KiB or longer, at which Forgejo stops reading the file: this line
     * and every line after it are not read.
     */
    case EndsReading = 'ends_reading';
}
