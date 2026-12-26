# @nightworksio/lunarlight-forge-ci

GitHub's, GitLab's and Forgejo's CI and compares past what
`@nightworksio/lunarlight-forge` reads:

- a repository's runs, pipelines and tasks, listed, read one at a time and
  polled, and a run's jobs;
- a commit's check suites and statuses, and the checks of one GitLab
  pipeline;
- a run, its failed jobs or one job started again;
- what a check came to, written on a commit: a status on every forge, each
  state as the forge names it and one it has no word for refused; and on
  GitHub a check run made and changed, with its annotations sent fifty to
  a request;
- two references compared, and the files a pull request changes.

Each call is a free function of the `Repository` of
`@nightworksio/lunarlight-forge`, and a flow of that package's kind: nothing
here sends a request, so any HTTP client sends them.

A check run is an app's: GitHub takes one only from a GitHub App's
installation token that has the `checks: write` permission, and answers any
other with `403`. A token without it reports through `setStatus`, which any
token that may write to the repository sets.

It reads every answer as the Rust crate `lunarlight-forge` does, and the
shared vectors in `vectors/forge` whose calls are this family's hold both to
that. It needs `@nightworksio/lunarlight-forge`, and nothing of Node's: it
runs in a Worker as it does in Node.
