# @nightworksio/lunarlight-forge-contents

GitHub's, GitLab's and Forgejo's repository contents past what
`@nightworksio/lunarlight-forge` reads:

- a repository read whole;
- a milestone by its id and a GitLab group's own milestones, issue counts of
  a milestone, and the issues in a milestone and those of a GitLab group;
- an organization's or a group's security alerts;
- a GitLab project's container images and their tags;
- a tree or one directory found to be nothing only where nothing is there,
  for a caller that acts on an empty one;
- one directory with each entry's size, a file at any reference with its
  `ETag`, and a file's bytes alone, asked again only for a change;
- a branch made with no history, its first commit a change of files, and
  one ensured: read, and made only where it is not there;
- a set of files written onto a branch: each read, a function of the
  caller's asked what it should hold, and those that change committed, each
  only where it is still as it was read.

Each call is a free function of the `Repository`, `Owner` or `Listing` of
`@nightworksio/lunarlight-forge`, and a flow of that package's kind: nothing
here sends a request, so any HTTP client sends them.

It reads every answer as the Rust crate `lunarlight-forge` does, and the
shared vectors in `vectors/forge` whose calls are this family's hold both to
that. It needs `@nightworksio/lunarlight-forge`, and nothing of Node's: it
runs in a Worker as it does in Node.
