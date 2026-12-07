<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

/** What an owner a line names is, by the name it has in every language. */
enum OwnerKind: string
{
    /** A person by login: `@login` on GitHub and Forgejo. */
    case User = 'user';
    /** An organisation's team: `@org/team` on GitHub and Forgejo. */
    case Team = 'team';
    /** A GitLab group or subgroup: `@group/subgroup`. */
    case Group = 'group';
    /** A GitLab `@name`: a person or a top-level group, which the file alone does not tell apart. */
    case Name = 'name';
    /** A person by email address. */
    case Email = 'email';
    /**
     * A GitLab role, `@@developer`, `@@maintainer` or `@@owner`, which GitLab also reads with an
     * `s` and in any case.
     */
    case Role = 'role';
}
