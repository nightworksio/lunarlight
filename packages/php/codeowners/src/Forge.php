<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

/**
 * The forge a CODEOWNERS file is written for, which says how each of its lines is read, by its
 * name in lower case.
 *
 * The three read the same file name in three dialects, and a file read in the wrong one gives
 * other owners, or none, without an error.
 */
enum Forge: string
{
    /** GitHub: gitignore-style patterns, the last matching line deciding a path's owners. */
    case GitHub = 'github';
    /**
     * GitLab: `fnmatch` patterns in sections, the last matching entry of each section deciding
     * its owners, and `!` exempting a path from its section.
     */
    case GitLab = 'gitlab';
    /**
     * Forgejo, and Gitea, which reads the same: Go regular expressions, every matching line
     * applying, and `!` applying to each path its expression does not match.
     */
    case Forgejo = 'forgejo';

    /** Its name in lower case, `github`, `gitlab` or `forgejo`: what a configuration and a vector write. */
    public function name(): string
    {
        return $this->value;
    }

    /** The forge `name` names, as {@see Forge::name()} writes it. */
    public static function named(string $name): ?self
    {
        return self::tryFrom($name);
    }

    /** Its name as it spells it: `GitHub`, `GitLab` or `Forgejo`. */
    public function spelt(): string
    {
        return $this->name;
    }

    /**
     * Where the forge looks for the file, below the repository's root, in the order it looks:
     * the first that is there is the one it reads, and the others are not read at all.
     *
     * GitHub looks in `.github/`, the root and `docs/`; GitLab in the root, `docs/` and
     * `.gitlab/`; Forgejo in the root, `docs/`, `.gitea/` and `.forgejo/`.
     *
     * @return list<string>
     */
    public function places(): array
    {
        return match ($this) {
            self::GitHub => ['.github/CODEOWNERS', 'CODEOWNERS', 'docs/CODEOWNERS'],
            self::GitLab => ['CODEOWNERS', 'docs/CODEOWNERS', '.gitlab/CODEOWNERS'],
            self::Forgejo => ['CODEOWNERS', 'docs/CODEOWNERS', '.gitea/CODEOWNERS', '.forgejo/CODEOWNERS'],
        };
    }
}
