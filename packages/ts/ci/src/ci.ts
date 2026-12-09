// Which CI runs a job, by the variable each sets in every job it runs, as the Rust crate tells them.

/** A CI whose variables are read here, by its name in every language. */
export type Ci =
    | 'forgejo_actions'
    | 'gitea_actions'
    | 'github_actions'
    | 'gitlab_ci'
    | 'buildkite'
    | 'circleci'
    | 'azure_pipelines'
    | 'bitbucket_pipelines'
    | 'jenkins';

/**
 * The environment variables a CI set for a job, as the caller read them: nothing here reads the
 * environment. A variable set to nothing is taken as one that is not set, as every CI here writes an
 * empty value for one that does not apply.
 */
export type Variables = Readonly<Record<string, string | undefined>>;

/** Each CI's title as its makers write it, in the order they are told apart. */
const TITLES: Readonly<Record<Ci, string>> = {
    forgejo_actions: 'Forgejo Actions',
    gitea_actions: 'Gitea Actions',
    github_actions: 'GitHub Actions',
    gitlab_ci: 'GitLab CI',
    buildkite: 'Buildkite',
    circleci: 'CircleCI',
    azure_pipelines: 'Azure Pipelines',
    bitbucket_pipelines: 'Bitbucket Pipelines',
    jenkins: 'Jenkins',
};

/**
 * Every CI, in the order they are told apart: Forgejo before Gitea, which Forgejo's runner says it
 * is too, and both before GitHub, which each says it is.
 */
export const CIS: readonly Ci[] = Object.keys(TITLES) as Ci[];

/** The variable each sets: to `true`, or where `true` is `undefined`, to anything. */
const MARKS: Readonly<Record<Ci, readonly [string, 'true' | undefined]>> = {
    forgejo_actions: ['FORGEJO_ACTIONS', 'true'],
    gitea_actions: ['GITEA_ACTIONS', 'true'],
    github_actions: ['GITHUB_ACTIONS', 'true'],
    gitlab_ci: ['GITLAB_CI', 'true'],
    buildkite: ['BUILDKITE', 'true'],
    circleci: ['CIRCLECI', 'true'],
    azure_pipelines: ['TF_BUILD', undefined],
    bitbucket_pipelines: ['BITBUCKET_BUILD_NUMBER', undefined],
    jenkins: ['BUILD_TAG', undefined],
};

/** Its name as its makers write it, for a sentence that names it. */
export function title(ci: Ci): string {
    return TITLES[ci];
}

/** The value of the variable `name`, where it is set to something. */
export function variable(variables: Variables, name: string): string | undefined {
    const value = Object.hasOwn(variables, name) ? variables[name] : undefined;
    return value === '' ? undefined : value;
}

/** The CI the job runs in, by the variable each sets in every job it runs; nothing where it is none of these. */
export function detect(variables: Variables): Ci | undefined {
    return CIS.find((ci) => {
        const [name, value] = MARKS[ci];
        const set = variable(variables, name);
        return value === undefined ? set !== undefined : set === value;
    });
}
