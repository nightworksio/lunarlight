<?php

declare(strict_types=1);

namespace Lunarlight\Ci;

/** A CI whose variables are read here, by its name in every language. */
enum Ci: string
{
    /** Forgejo Actions, which sets `FORGEJO_ACTIONS` to `true`, and GitHub's variables beside its own. */
    case ForgejoActions = 'forgejo_actions';
    /** Gitea Actions, which sets `GITEA_ACTIONS` to `true`, and GitHub's variables beside its own. */
    case GiteaActions = 'gitea_actions';
    /** GitHub Actions, which sets `GITHUB_ACTIONS` to `true`. */
    case GithubActions = 'github_actions';
    /** GitLab CI, which sets `GITLAB_CI` to `true`. */
    case GitlabCi = 'gitlab_ci';
    /** Buildkite, which sets `BUILDKITE` to `true`. */
    case Buildkite = 'buildkite';
    /** CircleCI, which sets `CIRCLECI` to `true`. */
    case Circleci = 'circleci';
    /** Azure Pipelines, which sets `TF_BUILD`, to `True`. */
    case AzurePipelines = 'azure_pipelines';
    /** Bitbucket Pipelines, which sets `BITBUCKET_BUILD_NUMBER`. */
    case BitbucketPipelines = 'bitbucket_pipelines';
    /** Jenkins, which sets `BUILD_TAG`, to `jenkins-<job>-<build number>`. */
    case Jenkins = 'jenkins';

    /**
     * The CI the job runs in, by the variable each sets in every job it runs, told apart in the
     * order the cases are declared: Forgejo before Gitea, which Forgejo's runner says it is too,
     * and both before GitHub, which each says it is. Nothing where it is none of these.
     */
    public static function detect(Variables $variables): ?self
    {
        foreach (self::cases() as $ci) {
            if ($ci->marked($variables)) {
                return $ci;
            }
        }

        return null;
    }

    /** Its name as its makers write it, for a sentence that names it. */
    public function title(): string
    {
        return match ($this) {
            self::ForgejoActions => 'Forgejo Actions',
            self::GiteaActions => 'Gitea Actions',
            self::GithubActions => 'GitHub Actions',
            self::GitlabCi => 'GitLab CI',
            self::Buildkite => 'Buildkite',
            self::Circleci => 'CircleCI',
            self::AzurePipelines => 'Azure Pipelines',
            self::BitbucketPipelines => 'Bitbucket Pipelines',
            self::Jenkins => 'Jenkins',
        };
    }

    private function marked(Variables $variables): bool
    {
        return match ($this) {
            self::ForgejoActions => $variables->get('FORGEJO_ACTIONS') === 'true',
            self::GiteaActions => $variables->get('GITEA_ACTIONS') === 'true',
            self::GithubActions => $variables->get('GITHUB_ACTIONS') === 'true',
            self::GitlabCi => $variables->get('GITLAB_CI') === 'true',
            self::Buildkite => $variables->get('BUILDKITE') === 'true',
            self::Circleci => $variables->get('CIRCLECI') === 'true',
            self::AzurePipelines => $variables->get('TF_BUILD') !== null,
            self::BitbucketPipelines => $variables->get('BITBUCKET_BUILD_NUMBER') !== null,
            self::Jenkins => $variables->get('BUILD_TAG') !== null,
        };
    }
}
