<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/** What an entry of a tree is. */
enum EntryKind: string
{
    /** A file. */
    case File = 'file';
    /** A file git marks executable. */
    case Executable = 'executable';
    /** A symbolic link, whose blob holds where it leads. */
    case Link = 'link';
    /** A directory. */
    case Directory = 'directory';
    /** A submodule: a commit of another repository. */
    case Submodule = 'submodule';

    /**
     * The kind of an entry of git's `kind` and `mode`; null for an object git has no tree entry of.
     *
     * @internal
     */
    public static function of(#[SensitiveParameter] string $kind, #[SensitiveParameter] string $mode): ?self
    {
        return match (true) {
            $kind === 'blob' && $mode === '100755' => self::Executable,
            $kind === 'blob' && $mode === '120000' => self::Link,
            $kind === 'blob' => self::File,
            $kind === 'tree' => self::Directory,
            $kind === 'commit' => self::Submodule,
            default => null,
        };
    }
}
