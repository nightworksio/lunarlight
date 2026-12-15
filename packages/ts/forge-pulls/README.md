# @nightworksio/lunarlight-forge-pulls

GitHub's, GitLab's and Forgejo's pull requests and merge queues, past what
`@nightworksio/lunarlight-forge` reads: a pull request read in detail, those
into one base and those open across an owner, its reviews, label events,
comments and pushes, merged, brought up to date and approved, and GitLab's
merge trains. Each call is a free function of the `Repository`, `Owner` or
`Api` of `@nightworksio/lunarlight-forge`, and a flow of that package's kind:
nothing here sends a request, so any HTTP client sends them. It reads every
answer as the Rust crate `lunarlight-forge` does, and the shared vectors in
`vectors/forge` whose calls are this family's hold both to that. It needs
`@nightworksio/lunarlight-forge`, and nothing of Node's: it runs in a Worker
as it does in Node.
