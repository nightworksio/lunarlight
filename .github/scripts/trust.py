#!/usr/bin/env python3
"""Sets the trusted publisher of every crate on crates.io, or of every
TypeScript package on npm, that a release publishes: this repository's
release.yml, in the environment of that registry. The owner runs it once,
after the first release put each one there, as a registry sets a trusted
publisher only on what it holds.

    trust.py crates   with CRATES_IO_TOKEN, a token of crates.io whose
                      scope is trusted-publishing
    trust.py npm      with an npm of 11.15.0 or later that is logged in,
                      which asks for a second factor once

A crate or a package whose trusted publisher is this one already is left.
crates.io holds up to five of them to a crate; npm holds one to a package,
so a package with another is named, and left for its owner to revoke. From
then on a release publishes by trusted publishing alone, and the tokens
the first one used are revoked.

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
    for crate, _ in crates.ordered(crates.published(crates.metadata())):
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


def on_npm() -> list[str]:
    failed = []
    for package in npm.shipped():
        name = json.loads((package / "package.json").read_text())["name"]
        listed = subprocess.run(["npm", "trust", "list", name, "--json"], capture_output=True, text=True,
                                check=False)
        try:
            held = json.loads(listed.stdout) if listed.returncode == 0 and listed.stdout.strip() else []
        except json.JSONDecodeError:
            held = []
        held = held if isinstance(held, list) else [held]
        if any(config.get("file") == WORKFLOW and config.get("environment") == "npm" for config in held):
            print(f"trust: {name} is published by {WORKFLOW} already")
            continue
        if held:
            print(f"trust: {name} has another trusted publisher; `npm trust list {name}` names it", file=sys.stderr)
            failed.append(name)
            continue
        done = subprocess.run(["npm", "trust", "github", name, "--repo", f"{OWNER}/{REPOSITORY}", "--file", WORKFLOW,
                               "--env", "npm", "--allow-publish", "--yes"], check=False)
        if done.returncode != 0:
            failed.append(name)
    return failed


def main(arguments: list[str]) -> int:
    commands = {"crates": on_crates, "npm": on_npm}
    if len(arguments) != 1 or arguments[0] not in commands:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        failed = commands[arguments[0]]()
    except crates.Stop as stop:
        print(f"trust: {stop}", file=sys.stderr)
        return 1
    if failed:
        print(f"trust: no trusted publisher was set for {', '.join(failed)}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
