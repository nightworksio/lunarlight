# @nightworksio/lunarlight-forge-pulls

GitHub's, GitLab's and Forgejo's pull requests and merge queues past what
`@nightworksio/lunarlight-forge` reads:

- a pull request read in detail, with the accounts it names by their
  numbers, those into one base, those from one head of the repository's
  own, and those open across an owner;
- the pull request of a branch kept up to date by a marker it carries, as
  `keepComment` keeps a comment, with none made beside another's;
- its commits, `pullCommits`, with the accounts its forge ties each to, a
  list GitHub may have cut never whole;
- its reviews, an approval, and a merge by the method named and its branch
  brought up to date, each at the head seen;
- the comments, label events and pushes of an issue or a pull request;
- GitLab's merge trains read whole and the car of one merge request;
- whether a pull request waits in GitHub's merge queue, and whether a
  GraphQL API takes a mutation.

Each call is a free function of the `Repository`, `Owner` or `Api` of
`@nightworksio/lunarlight-forge`, and a flow of that package's kind: nothing
here sends a request, so any HTTP client sends them.

It reads every answer as the Rust crate `lunarlight-forge` does, and the
shared vectors in `vectors/forge` whose calls are this family's hold both to
that. It needs `@nightworksio/lunarlight-forge`, and nothing of Node's: it
runs in a Worker as it does in Node.
