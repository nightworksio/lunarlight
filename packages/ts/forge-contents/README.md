# @nightworksio/lunarlight-forge-contents

GitHub's, GitLab's and Forgejo's repositories' contents, past what
`@nightworksio/lunarlight-forge` reads: a repository read whole, issue counts,
container images and their tags, and a file read as its bytes, asked again
only for a change. Each call is a free function of the `Repository`, `Owner`
or `Api` of `@nightworksio/lunarlight-forge`, and a flow of that package's
kind: nothing here sends a request, so any HTTP client sends them. It reads
every answer as the Rust crate `lunarlight-forge` does, and the shared vectors
in `vectors/forge` whose calls are this family's hold both to that. It needs
`@nightworksio/lunarlight-forge`, and nothing of Node's: it runs in a Worker
as it does in Node.
