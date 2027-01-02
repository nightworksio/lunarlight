# @nightworksio/lunarlight-forge-admin

GitHub's, GitLab's and Forgejo's administration of repositories and owners,
past what `@nightworksio/lunarlight-forge` reads:

- an app's installations and an app by its slug;
- a GitLab namespace's kind, the access an account has to a repository, an
  account's id, and a GitLab token's account, state and scopes, its granular
  ones too;
- whose account a user's token is, after a sign-in that named no subject:
  its number, login, name, and its primary address where the forge marks it
  verified;
- the same by its login alone, `login`, in one request without the
  account's addresses, a GitLab job's token by the job it is and a GitHub
  job's by the account its GraphQL API says it acts as;
- any other account by its login or its number, `account` and `accountById`;
- a token's scopes, `tokenScopes`, none of them told from a forge that tells
  none;
- GitHub's workflow and Actions permissions;
- an owner's teams and their members, and an owner's repositories in an
  order and their custom properties;
- webhooks, their secret and address held as secrets, and GitLab's
  integrations;
- CI secrets read by name and written, each value in a sealed body.

Each call is a free function of the `Repository`, `Owner` or `Api` of
`@nightworksio/lunarlight-forge`, and a flow of that package's kind: nothing
here sends a request, so any HTTP client sends them.

It reads every answer as the Rust crate `lunarlight-forge` does, and the
shared vectors in `vectors/forge` whose calls are this family's hold both to
that. It needs `@nightworksio/lunarlight-forge`, `-http`, `-secret` and `-bytes`, and
nothing of Node's: it runs in a Worker as it does in Node.
