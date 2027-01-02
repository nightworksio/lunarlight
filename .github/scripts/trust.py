#!/usr/bin/env python3
"""Sets the trusted publisher of every crate on crates.io, or of every
TypeScript package on npm, that a release publishes: this repository's
release.yml, in the environment of that registry. The owner runs it after
the first release, a candidate, put each one there, as a registry sets a
trusted publisher only on what it holds.

    trust.py crates        with CRATES_IO_TOKEN, a token of crates.io whose
                           scope is trusted-publishing
    trust.py npm [again]   with an npm of 11.15.0 or later that is logged
                           in, which asks for a second factor once

On npm the publisher may stage a version and not publish one, so what this
repository's workflow puts there waits for the owner (npm.py).

npm drops a trusted publisher that published nothing in its first two days:
it is run for npm on the day a release is cut. Where that release came too
late, `again` takes this publisher off each package npm names it for, and
sets it anew.

A crate or a package whose trusted publisher is this one already is left.
One of npm's with another publisher is named and left for its owner to
revoke, and so is this one where it may do more than stage, unless `again`
is given. One is this repository's where its owner, its name, the workflow
and the environment all are; npm that says no repository, or nothing that
can be read, is not taken for an answer, and the package is named. From then on a release publishes by trusted publishing alone, and
the tokens the first one used are revoked.

It exits 0 when each has its trusted publisher, 1 naming each that has
not, and 2 on a command it does not know."""
import json
import os
import subprocess
import sys
import urllib.error

import crates
import npm

OWNER, REPOSITORY, WORKFLOW = "nightworksio", "lunarlight", "release.yml"


def ours(config: dict, environment: str) -> bool:
    return (config.get("repository_owner", "").lower(), config.get("repository_name"),
            config.get("workflow_filename"), config.get("environment")) == (OWNER, REPOSITORY, WORKFLOW,
                                                                             environment)


def on_crates() -> list[str]:
    token = os.environ.get("CRATES_IO_TOKEN", "")
    if not token:
        print("trust: CRATES_IO_TOKEN is a token of crates.io whose scope is trusted-publishing", file=sys.stderr)
        return ["every crate"]
    endpoint = f"{crates.registry()}/api/v1/trusted_publishing/github_configs"
    headers = {"Authorization": token}
    failed = []
    for crate, _ in crates.everything():
        try:
            held = crates.asked(f"{endpoint}?crate={crate.name}", "GET", headers=headers)["github_configs"]
            if any(ours(config, "crates") for config in held):
                print(f"trust: {crate.name} is published by {WORKFLOW} already")
                continue
            crates.asked(endpoint, "POST", {"github_config": {
                "crate": crate.name, "repository_owner": OWNER, "repository_name": REPOSITORY,
                "workflow_filename": WORKFLOW, "environment": "crates"}}, headers=headers)
            print(f"trust: {crate.name} is published by {WORKFLOW} in the environment crates")
        except urllib.error.HTTPError as error:
            print(f"trust: crates.io refused {crate.name} ({error.code}): {error.read().decode()}", file=sys.stderr)
            failed.append(crate.name)
    return failed


# What a trusted publisher on npm may do: stage a version, and no more.
MAY = ["createStagedPackage"]


def publishers(name: str) -> list[dict] | None:
    """Each trusted publisher npm names of a package, or None where it does
    not say. npm writes one JSON document for each, one after another."""
    listed = subprocess.run(["npm", "trust", "list", name, "--json"], capture_output=True, text=True, check=False)
    if listed.returncode != 0:
        return None
    text, at, found = listed.stdout.strip(), 0, []
    while at < len(text):
        try:
            said, at = json.JSONDecoder().raw_decode(text, at)
        except json.JSONDecodeError:
            return None
        found += said if isinstance(said, list) else [said]
        at += len(text[at:]) - len(text[at:].lstrip())
    return found if all(isinstance(each, dict) for each in found) else None


def ours_on_npm(config: dict) -> bool:
    return (str(config.get("repository", "")).lower(), config.get("file"),
            config.get("environment")) == (f"{OWNER}/{REPOSITORY}", WORKFLOW, "npm")


def on_npm(again: bool = False) -> list[str]:
    failed = []
    for name in npm.names():
        held = publishers(name)
        if held is None:
            print(f"trust: npm did not say which trusted publishers {name} has", file=sys.stderr)
            failed.append(name)
            continue
        own = [config for config in held if ours_on_npm(config)]
        if again:
            for config in own:
                subprocess.run(["npm", "trust", "revoke", name, f"--id={config.get('id')}"], check=False)
            held = [config for config in held if config not in own]
        elif own == held and own and all(config.get("permissions") == MAY for config in own):
            print(f"trust: {name} is staged by {WORKFLOW} already")
            continue
        if held:
            print(f"trust: {name} has another trusted publisher; `npm trust list {name}` names it", file=sys.stderr)
            failed.append(name)
            continue
        done = subprocess.run(["npm", "trust", "github", name, "--repo", f"{OWNER}/{REPOSITORY}", "--file", WORKFLOW,
                               "--env", "npm", "--allow-stage-publish", "--yes"], check=False)
        if done.returncode != 0:
            failed.append(name)
    return failed


def main(arguments: list[str]) -> int:
    commands = {"crates": on_crates, "npm": on_npm}
    again = arguments == ["npm", "again"]
    if not again and (len(arguments) != 1 or arguments[0] not in commands):
        print(__doc__, file=sys.stderr)
        return 2
    try:
        failed = on_npm(again=True) if again else commands[arguments[0]]()
    except crates.Stop as stop:
        print(f"trust: {stop}", file=sys.stderr)
        return 1
    if failed:
        print(f"trust: no trusted publisher was set for {', '.join(failed)}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
