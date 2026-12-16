# The fixture project

What lunarlight-check's tests run each tier over: a project's files as
the tiers read them. Each test copies it into a directory of its own,
makes it a repository of one commit, and puts fakes of the heavy tools
(cargo and its subcommands, gitleaks) first on the PATH, so the kit's
scripts the command runs are run for real.
