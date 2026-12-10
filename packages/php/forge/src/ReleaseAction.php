<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/** What a release event did, as every forge's actions are read into one, by its name in every language. */
enum ReleaseAction: string
{
    /** Published it: `published` on GitHub, Forgejo and Gitea, and GitLab's `create`, which has no drafts. */
    case Published = 'published';
    /** Edited it: GitHub's `edited`, Forgejo's and Gitea's `updated`, and GitLab's `update`. */
    case Edited = 'edited';
    /** Deleted it: `deleted`, and GitLab's `delete`. */
    case Deleted = 'deleted';
    /**
     * Anything else, such as GitHub's `created` of a draft, `released` and `unpublished`, which the
     * event's {@see ReleaseEvent::said()} names.
     */
    case Other = 'other';

    /** The action `forge` names `said`. */
    public static function named(
        Forge $forge,
        #[SensitiveParameter]
        string $said,
    ): self {
        return match ([$forge, $said]) {
            [Forge::GitLab, 'create'], [Forge::GitHub, 'published'], [Forge::Forgejo, 'published'] => self::Published,
            [Forge::GitLab, 'update'], [Forge::GitHub, 'edited'], [Forge::Forgejo, 'updated'] => self::Edited,
            [Forge::GitLab, 'delete'], [Forge::GitHub, 'deleted'], [Forge::Forgejo, 'deleted'] => self::Deleted,
            default => self::Other,
        };
    }
}
