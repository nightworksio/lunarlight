# Asking a registry or a forge from a script

A script in any language asks what a component knows by starting one
program, `lunarlight-ask`, and reading JSON. It asks image registries,
package registries and forges, and compares versions. It changes nothing
at any of them.

| What you get | Where |
|---|---|
| the answer, one JSON object on one line | the standard output |
| why there is none, one problem document on one line | the standard error |
| which kind of problem it is | the exit code |

The [crate README](../../crates/lunarlight-ask/README.md) lists every
question, and each exit code with what it means.

## Pin an image to its digest

A tag moves and a digest does not. This writes the digest a tag names,
and stops where the registry has no such image:

```sh
set -eu
image=ghcr.io/acme/app
digest=$(lunarlight-ask oci manifest "$image:1.4" | jq -er .digest)
echo "FROM $image@$digest" > Dockerfile.pinned
```

Add `--platform linux/arm64` for the one image of a platform, which is
what a build for that platform holds. Its answer has both digests: `digest`
is the image's, and `index` that of the list the tag names.

## Say which dependencies are behind

`registry versions` names the highest version by the registry's own order,
and `version compare` says how large the step to it is. In Python, with
nothing installed beside the command:

```python
import json
import subprocess
import sys

MISSING, LIMITED, UNREACHED, LATE = 3, 5, 7, 8


def ask(*words):
    ran = subprocess.run(["lunarlight-ask", *words], capture_output=True, text=True)
    if ran.returncode == 0:
        return json.loads(ran.stdout)
    problem = json.loads(ran.stderr)
    if ran.returncode == MISSING:
        return None
    if ran.returncode in (LIMITED, UNREACHED, LATE):
        sys.exit(f"try again later: {problem['detail']}")
    sys.exit(f"{problem['detail']} {problem['todo']}")


for package, used in {"react": "19.0.0", "left-pad": "1.3.0"}.items():
    found = ask("registry", "versions", "npm", package)
    if found is None or found["highest"] is None:
        print(f"{package}: not published")
        continue
    step = ask("version", "compare", "semver", used, found["highest"])
    if step["standing"] == "earlier":
        print(f"{package}: {used} is a {step['step']} step behind {found['highest']}")
```

A registry that lists page by page, as crates.io and Docker Hub do, is
read ten pages back, the newest first. `whole` says whether that was all.

## Deploy only what CI passed

On the machine that deploys, this asks a forge what each check of a commit
came to, and goes on only where every one that counts has passed:

```sh
set -eu
checks=$(lunarlight-ask forge checks github acme/app "$COMMIT" \
  --token-env FORGE_TOKEN)
echo "$checks" | jq -e '
  .whole and (.items | length > 0)
  and all(.items[]; .state == "passed" or .allowed_to_fail)' > /dev/null
```

`whole` is read first: a listing that stopped with more to read may have
left out the check that failed. The token is named by its variable and is
never an argument, which every process of the machine can read. A job of
the commit's own CI is one of its checks, and pending while it asks, so it
leaves itself out by its `name`.

## A service of your own

A request leads to the public internet and nowhere else, so an address
somebody else wrote cannot turn a script on your own network. A host of
your own is named:

```sh
lunarlight-ask forge releases gitlab group/app \
  --api https://git.internal/api/v4 --inside git.internal \
  --token-env GITLAB_TOKEN
```

With `--inside`, requests lead to the hosts named so and to no other. Name
each one the service leads to: an image registry often sends for a token to
another host, which `--token-service` names as well.

## Install it

`cargo install lunarlight-ask` builds it from crates.io once the first
release is out. Until then, and at a commit you pin:

```sh
cargo install --locked --git https://github.com/nightworksio/lunarlight \
  --rev "$COMMIT" lunarlight-ask
```
