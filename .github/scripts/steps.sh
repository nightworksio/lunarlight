# shellcheck shell=bash
# For a script that runs one check after another and sources this file: each
# is run whether or not another failed, but where it needs what that one
# makes (`passed`), and the ones that failed are named together at the end,
# so one run names every fault there is. A run where nothing fails does what it would
# do without this, and no more.

failed=()

# try <name> <command> [<argument>...]: runs the command, and where it fails
# keeps <name> and goes on. The command may be a function. It runs in a
# shell of its own where `set -e` holds, which bash leaves out of a function
# that stands before `||` or in an `if`: one that fails halfway would go on
# there and answer by its last command. So a directory it changes to and a
# variable it sets are its own.
try() {
  local name="$1" status
  shift
  set +e
  (
    set -e
    "$@"
  )
  status=$?
  set -e
  if [[ "$status" -ne 0 ]]; then
    failed+=("$name")
  fi
}

# passed <name>: whether neither a check of that name nor one of its parts,
# `<name>, <part>`, failed: what a later one that needs it asks first.
passed() {
  local name="$1" each
  for each in ${failed[@]+"${failed[@]}"}; do
    if [[ "$each" == "$name" || "$each" == "$name, "* ]]; then
      return 1
    fi
  done
}

# tried <script>: ends the script, red and with the list, where any failed.
tried() {
  if [[ "${#failed[@]}" -gt 0 ]]; then
    echo "${1}: these failed:" >&2
    printf '  %s\n' "${failed[@]}" >&2
    exit 1
  fi
}
