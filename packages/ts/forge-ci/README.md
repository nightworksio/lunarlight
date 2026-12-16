# @nightworksio/lunarlight-forge-ci

GitHub's, GitLab's and Forgejo's CI and compares past what
`@nightworksio/lunarlight-forge` reads:

- a repository's runs, pipelines and tasks, listed, read one at a time and
  polled, and a run's jobs;
- a commit's check suites and statuses, and the checks of one GitLab
  pipeline;
- a run, its failed jobs or one job started again;
- two references compared, and the files a pull request changes.

Each call is a free function of the `Repository` of
`@nightworksio/lunarlight-forge`, and a flow of that package's kind: nothing
here sends a request, so any HTTP client sends them.

It reads every answer as the Rust crate `lunarlight-forge` does, and the
shared vectors in `vectors/forge` whose calls are this family's hold both to
that. It needs `@nightworksio/lunarlight-forge`, and nothing of Node's: it
runs in a Worker as it does in Node.
