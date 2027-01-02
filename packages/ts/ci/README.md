# @nightworksio/lunarlight-ci

The CI run's own OIDC ID token, from what its CI hands the job, as the
Rust crate `lunarlight-ci` has it: the same requests, the same tokens and
the same refusals by the same names. It reads no environment of its own
and needs nothing of Node's: it runs in a Worker as it does in Node.

```ts
import { Asking, idToken } from '@nightworksio/lunarlight-ci';
import { run } from '@nightworksio/lunarlight-http';

const found = idToken(process.env, { audience: 'https://sts.example' });
const token = found instanceof Asking ? await run(found, send) : found; // send: the caller's client
```

- `idToken` reads which way the job's CI hands it its token from the
  variables the caller hands over: held in a variable on GitLab CI,
  which the job's `id_tokens` names (`{ variable }`), on CircleCI, its
  second version first, and on Bitbucket Pipelines, for a step that says
  `oidc: true`; or the `Asking` request that GitHub Actions
  (and Forgejo and Gitea, where their runner sets the same variables) and
  Azure Pipelines (`{ serviceConnection }`, or the one its task names)
  answer with a token, a flow of one request.
- A token is checked to be a JWT of at most 16 KiB whose claims are a
  JSON object and, where an audience is asked, to name it. It is a
  `Secret`, which the oauth package takes as a client assertion or the
  subject of a token exchange, for a cloud that trusts the CI in place
  of a stored key.
- No token, no request token and no URL asked is shown where a request
  is printed, and no `IdTokenError` quotes one; each has a `kind`, the
  same word in every language, and explains itself as a problem. One that
  refuses the URL to ask says what is wrong with it, as its `fault`.

What a job writes to its log, its outputs and its summary is written
here as the crate writes it, each a string:

- `annotation` is a workflow command no text in it can end, `masks` the
  commands that hide a `Secret`, and `output` a step's output in a
  heredoc no value ends, or an `OutputError` whose `kind` says why.
- `inert`, `continuing` and `LogLine` keep text from starting a command
  of any runner, a line or a stream at a time; `inertJson` does so for
  JSON on one line.
- `inline` quotes text in a summary as no markup, and `summary` keeps one
  within `MOST_STEP_SUMMARY_BYTES`, leaving out the last sections first.

What a job's variables say of its run, workflow files and GitHub
Actions' cache and artifacts are the Rust crate's.
