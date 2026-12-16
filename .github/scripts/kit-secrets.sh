#!/usr/bin/env bash
# No secret in any commit: gitleaks over the history of the repository the
# working directory is in, by the `.gitleaks.toml` of that directory where
# there is one and by gitleaks' own rules otherwise, what it finds redacted.
# LOG_OPTS narrows the commits read, as `git log` takes them, or is empty
# for every commit. The kit's secrets action runs it, and lunarlight-check
# secrets the copy the command carries, so both read a history alike.
set -euo pipefail

exec gitleaks git --no-banner --redact --exit-code 1 ${LOG_OPTS:+"--log-opts=${LOG_OPTS}"} .
