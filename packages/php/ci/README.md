# nightworksio/lunarlight-ci

The CI run's own OIDC ID token, from what its CI hands the job, and a
GitHub Actions workflow file read: its triggers, its permissions, its jobs
and each `uses:` with whether it is pinned. As the Rust crate
`lunarlight-ci` reads them, held to the same vectors. PHP 8.4.

```php
use Lunarlight\Ci\Ask;
use Lunarlight\Ci\Asking;
use Lunarlight\Ci\IdToken;
use Lunarlight\Ci\Variables;
use Lunarlight\Ci\Workflow\Workflow;
use Lunarlight\OAuth\Client;

$found = IdToken::find(new Variables(getenv()), new Ask(audience: 'api://AzureADTokenExchange'));
// GitHub Actions and Azure Pipelines are asked: send the request with the client the application has.
$token = $found instanceof Asking ? $found->read($http->send($found->request)) : $found;
$client = Client::assertion($clientId, $token); // a federated credential trusts the CI in place of a secret

foreach (Workflow::read(file_get_contents('.github/workflows/ci.yml'))->uses() as $used) {
    if (!$used->pinned()) {
        echo "line {$used->line}: {$used->text} is not pinned to a full commit\n";
    }
}
```

- `IdToken::find` reads which way the job's CI hands it its token from the
  variables the caller hands over, never the environment itself: held in
  a variable on GitLab CI, which the job's `id_tokens` names, on
  CircleCI, its second version first, and on Bitbucket Pipelines, for a
  step that says `oidc: true`; or the `Asking` request GitHub
  Actions (and Forgejo and Gitea, where their runner sets the same
  variables) and Azure Pipelines answer one to, a flow of one request. A
  token is checked to be a JWT of at most 16 KiB whose claims are a JSON
  object, and, where an audience is asked, to name it. The token, the
  request token and the URL asked are secrets that no dump shows and no
  error quotes.
- `Workflow::read` reads a workflow through the `yaml` package within the
  bounds it is handed: anchors are the values they name, a merge key is
  refused as a runner refuses it, and an expression is kept as text,
  never evaluated. A key it has no use for is passed over; one it reads
  is held to the shape a runner takes, and refused at its line otherwise.
- `ActionFile::read` reads an action's `action.yml` the same way: its
  name, what `runs.using` it runs on, and a composite action's steps,
  whose `uses()` a pin check reads beside a workflow's.
- `Uses::read` reads a `uses:` by the runner's grammar:
  `owner/repository[/path]@ref`, `./path` and `docker://image`. It is
  pinned where what it names cannot change: an action at a full commit in
  lower case, an image by its `sha256:` digest, or one of the workflow's
  own repository.

Each error has a `kind`, the same word in every language, and explains
itself as a problem. What a job's variables say of its run, what it writes
to its log and summary, and GitHub Actions' cache and artifacts are the
Rust crate's alone.
