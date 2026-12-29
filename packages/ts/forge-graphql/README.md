# @nightworksio/lunarlight-forge-graphql

A caller's own queries of GitHub's and GitLab's GraphQL APIs, past what
`@nightworksio/lunarlight-forge` asks of them for its own calls:

- a query or a mutation a caller writes, its data kept beside the errors it
  lists and GitHub's rate limit read where it asks;
- a connection of such a query listed page by page by the cursor each page
  ends at;
- several repositories' newest releases and tags asked in one query, one that
  is refused leaving the others read;
- many files read in one query, each blob the answer holds whole as text;
- many files read at one commit, each with the revision a write names, one
  that is too long or no file told of its own path;
- a GitHub branch with no history made of any number of files;
- a repository's tags the newest first, so that a poll of them stops at a name
  it knows;
- a change of files written on a GitHub branch as one commit in two
  requests, whatever the files;
- files, or a GitHub branch's whole tree, written from a head the caller
  knows, no revision of each named, the branch moved from that head alone.

Each is a free function of the `Api` or `Repository` of
`@nightworksio/lunarlight-forge`, asked at the GraphQL endpoint it names with
its token, and a flow of that package's kind: nothing here sends a request,
so any HTTP client sends them.

It reads every answer as the Rust crate `lunarlight-forge` does, and the
shared vectors in `vectors/forge` whose calls are these hold both to that. It
needs `@nightworksio/lunarlight-forge`, `-json` and `-bytes`, and nothing of
Node's: it runs in a Worker as it does in Node.
