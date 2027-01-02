//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};

/// It is the title of what typos checks. typos is a program that looks for misspelt words.
pub(crate) const fn typos_title() -> Message<'static> {
    Message::plain("check.typos.title", "Spelling")
}

/// typos is a program that looks for misspelt words.
pub(crate) const fn typos_holds() -> Message<'static> {
    Message::plain("check.typos.holds", "typos finds no misspelling")
}

/// typos is a program that looks for misspelt words.
pub(crate) const fn typos_broken() -> Message<'static> {
    Message::plain("check.typos.broken", "typos finds a misspelling")
}

/// It is what a finding of typos means. typos is a program that looks for misspelt words.
pub(crate) const fn typos_means() -> Message<'static> {
    Message::plain("check.typos.means", "a word is misspelt, or typos was not taught a word it does not know")
}

/// It is what to do about a finding of typos. typos is a program that looks for misspelt words.
pub(crate) const fn typos_todo() -> Message<'static> {
    Message::plain("check.typos.todo", "correct the word, or teach it to typos in its configuration")
}

/// It is the title of what actionlint checks. actionlint is a program that reads the workflows of GitHub Actions.
pub(crate) const fn actionlint_title() -> Message<'static> {
    Message::plain("check.actionlint.title", "Workflows")
}

/// actionlint is a program that reads the workflows of GitHub Actions.
pub(crate) const fn actionlint_holds() -> Message<'static> {
    Message::plain("check.actionlint.holds", "actionlint finds every workflow sound")
}

/// actionlint is a program that reads the workflows of GitHub Actions.
pub(crate) const fn actionlint_broken() -> Message<'static> {
    Message::plain("check.actionlint.broken", "actionlint finds a fault in a workflow")
}

/// It is what a finding of actionlint means. actionlint is a program that reads the workflows of GitHub Actions.
pub(crate) const fn actionlint_means() -> Message<'static> {
    Message::plain("check.actionlint.means", "a workflow fails or misbehaves where actionlint says")
}

/// It is what to do about a finding of actionlint. actionlint is a program that reads the workflows of GitHub Actions.
pub(crate) const fn actionlint_todo() -> Message<'static> {
    Message::plain("check.actionlint.todo", "fix what actionlint names")
}

/// It is the title of what zizmor checks. zizmor is a program that looks for weaknesses in the workflows of GitHub Actions.
pub(crate) const fn zizmor_title() -> Message<'static> {
    Message::plain("check.zizmor.title", "Workflow security")
}

/// zizmor is a program that looks for weaknesses in the workflows of GitHub Actions.
pub(crate) const fn zizmor_holds() -> Message<'static> {
    Message::plain("check.zizmor.holds", "zizmor finds no weakness in the workflows")
}

/// zizmor is a program that looks for weaknesses in the workflows of GitHub Actions.
pub(crate) const fn zizmor_broken() -> Message<'static> {
    Message::plain("check.zizmor.broken", "zizmor finds a weakness in a workflow")
}

/// It is what a finding of zizmor means. zizmor is a program that looks for weaknesses in the workflows of GitHub Actions.
pub(crate) const fn zizmor_means() -> Message<'static> {
    Message::plain("check.zizmor.means", "a workflow can be turned against the repository where zizmor says")
}

/// It is what to do about a finding of zizmor. zizmor is a program that looks for weaknesses in the workflows of GitHub Actions.
pub(crate) const fn zizmor_todo() -> Message<'static> {
    Message::plain("check.zizmor.todo", "fix what zizmor names, or say beside it in the workflow why it is none")
}

/// It is the title of what shellcheck checks. shellcheck is a program that reads shell scripts. git tracks the files of a project.
pub(crate) const fn shellcheck_title() -> Message<'static> {
    Message::plain("check.shellcheck.title", "Scripts")
}

/// shellcheck is a program that reads shell scripts. git tracks the files of a project.
pub(crate) const fn shellcheck_holds() -> Message<'static> {
    Message::plain("check.shellcheck.holds", "shellcheck finds every script git tracks sound")
}

/// shellcheck is a program that reads shell scripts. git tracks the files of a project.
pub(crate) const fn shellcheck_broken() -> Message<'static> {
    Message::plain("check.shellcheck.broken", "shellcheck finds a fault in a script")
}

/// It is what a finding of shellcheck means. shellcheck is a program that reads shell scripts. git tracks the files of a project.
pub(crate) const fn shellcheck_means() -> Message<'static> {
    Message::plain("check.shellcheck.means", "a script misbehaves where shellcheck says")
}

/// It is what to do about a finding of shellcheck. shellcheck is a program that reads shell scripts. git tracks the files of a project.
pub(crate) const fn shellcheck_todo() -> Message<'static> {
    Message::plain("check.shellcheck.todo", "fix what shellcheck names")
}

/// It is the title of what gitleaks checks. gitleaks is a program that looks for secrets in the history of a repository.
pub(crate) const fn gitleaks_title() -> Message<'static> {
    Message::plain("check.gitleaks.title", "Secrets")
}

/// gitleaks is a program that looks for secrets in the history of a repository.
pub(crate) const fn gitleaks_holds() -> Message<'static> {
    Message::plain("check.gitleaks.holds", "gitleaks finds no secret in the commits read")
}

/// gitleaks is a program that looks for secrets in the history of a repository.
pub(crate) const fn gitleaks_broken() -> Message<'static> {
    Message::plain("check.gitleaks.broken", "gitleaks finds a secret in a commit")
}

/// It is what a finding of gitleaks means. gitleaks is a program that looks for secrets in the history of a repository.
pub(crate) const fn gitleaks_means() -> Message<'static> {
    Message::plain("check.gitleaks.means", "a credential is in the history, where anyone who can read the repository can read it, however the commits after it changed the file")
}

/// It is what to do about a finding of gitleaks. gitleaks is a program that looks for secrets in the history of a repository.
pub(crate) const fn gitleaks_todo() -> Message<'static> {
    Message::plain("check.gitleaks.todo", "revoke the credential and issue a new one, then take it out of the history, or teach gitleaks in .gitleaks.toml why it is none")
}

/// It is the title of what cargo deny checks. cargo deny is a program that checks what a project is built with against its own rules. A source is where a package comes from.
pub(crate) const fn deny_title() -> Message<'static> {
    Message::plain("check.deny.title", "Bans, licences and sources")
}

/// cargo deny is a program that checks what a project is built with against its own rules. A source is where a package comes from.
pub(crate) const fn deny_holds() -> Message<'static> {
    Message::plain("check.deny.holds", "cargo deny finds every dependency allowed by its ban, licence and source")
}

/// cargo deny is a program that checks what a project is built with against its own rules. A source is where a package comes from.
pub(crate) const fn deny_broken() -> Message<'static> {
    Message::plain("check.deny.broken", "cargo deny finds a dependency its configuration does not allow")
}

/// It is what a finding of cargo deny means. cargo deny is a program that checks what a project is built with against its own rules. A source is where a package comes from.
pub(crate) const fn deny_means() -> Message<'static> {
    Message::plain("check.deny.means", "a dependency is banned, under a licence not allowed, or from a source not trusted")
}

/// It is what to do about a finding of cargo deny. cargo deny is a program that checks what a project is built with against its own rules. A source is where a package comes from.
pub(crate) const fn deny_todo() -> Message<'static> {
    Message::plain("check.deny.todo", "replace the dependency, or allow it in deny.toml with the reason beside it")
}

/// It is the title of what cargo audit checks. cargo audit is a program that looks up known weaknesses. A lockfile names each package a project is built with, and one that is yanked was withdrawn by its makers.
pub(crate) const fn advisories_title() -> Message<'static> {
    Message::plain("check.advisories.title", "Advisories")
}

/// cargo audit is a program that looks up known weaknesses. A lockfile names each package a project is built with, and one that is yanked was withdrawn by its makers.
pub(crate) const fn advisories_holds() -> Message<'static> {
    Message::plain("check.advisories.holds", "no lockfile git tracks names a dependency with an advisory, or one that is yanked")
}

/// cargo audit is a program that looks up known weaknesses. A lockfile names each package a project is built with, and one that is yanked was withdrawn by its makers.
pub(crate) const fn advisories_broken() -> Message<'static> {
    Message::plain("check.advisories.broken", "a lockfile names a dependency with an advisory, or one that is yanked")
}

/// It is what a finding of cargo audit means. cargo audit is a program that looks up known weaknesses. A lockfile names each package a project is built with, and one that is yanked was withdrawn by its makers.
pub(crate) const fn advisories_means() -> Message<'static> {
    Message::plain("check.advisories.means", "a dependency the project is built with has a known weakness, or was withdrawn")
}

/// It is what to do about a finding of cargo audit. cargo audit is a program that looks up known weaknesses. A lockfile names each package a project is built with, and one that is yanked was withdrawn by its makers.
pub(crate) const fn advisories_todo() -> Message<'static> {
    Message::plain("check.advisories.todo", "update the dependency, or ignore the advisory in deny.toml with the reason beside it")
}

/// It is the title of what cargo llvm-cov checks. cargo llvm-cov is a program that runs the tests of a project, its suite, and measures which lines they run.
pub(crate) const fn suite_title() -> Message<'static> {
    Message::plain("check.suite.title", "Suite")
}

/// cargo llvm-cov is a program that runs the tests of a project, its suite, and measures which lines they run.
pub(crate) const fn suite_holds() -> Message<'static> {
    Message::plain("check.suite.holds", "cargo llvm-cov runs the suite and writes its report")
}

/// cargo llvm-cov is a program that runs the tests of a project, its suite, and measures which lines they run.
pub(crate) const fn suite_broken() -> Message<'static> {
    Message::plain("check.suite.broken", "cargo llvm-cov fails")
}

/// It is what a finding of cargo llvm-cov means. cargo llvm-cov is a program that runs the tests of a project, its suite, and measures which lines they run.
pub(crate) const fn suite_means() -> Message<'static> {
    Message::plain("check.suite.means", "a test fails, or the suite cannot be measured, so its coverage is unknown")
}

/// It is what to do about a finding of cargo llvm-cov. cargo llvm-cov is a program that runs the tests of a project, its suite, and measures which lines they run.
pub(crate) const fn suite_todo() -> Message<'static> {
    Message::plain("check.suite.todo", "make the suite pass under cargo llvm-cov")
}

/// It is the title of what cargo mutants checks. A mutant is a small change a program makes to the code, which the tests should notice.
pub(crate) const fn mutants_title() -> Message<'static> {
    Message::plain("check.mutants.title", "Mutants")
}

/// A mutant is a small change a program makes to the code, which the tests should notice.
pub(crate) const fn mutants_holds() -> Message<'static> {
    Message::plain("check.mutants.holds", "the tests catch every mutant taken")
}

/// A mutant is a small change a program makes to the code, which the tests should notice.
pub(crate) const fn mutants_broken() -> Message<'static> {
    Message::plain("check.mutants.broken", "a mutant the tests do not catch survives")
}

/// It is what a finding of cargo mutants means. A mutant is a small change a program makes to the code, which the tests should notice.
pub(crate) const fn mutants_means() -> Message<'static> {
    Message::plain("check.mutants.means", "a change to the code that no test notices is code no test holds to what it should do, or the suite fails or times out unmutated")
}

/// It is what to do about a finding of cargo mutants. A mutant is a small change a program makes to the code, which the tests should notice.
pub(crate) const fn mutants_todo() -> Message<'static> {
    Message::plain("check.mutants.todo", "write a test that catches each mutant named, or remove the code it mutates")
}

/// It is the title of what cargo fuzz checks. A fuzz target is code that is handed random input until something breaks.
pub(crate) const fn fuzz_title() -> Message<'static> {
    Message::plain("check.fuzz.title", "Fuzzing")
}

/// A fuzz target is code that is handed random input until something breaks.
pub(crate) const fn fuzz_holds() -> Message<'static> {
    Message::plain("check.fuzz.holds", "every fuzz target ran its time and held")
}

/// A fuzz target is code that is handed random input until something breaks.
pub(crate) const fn fuzz_broken() -> Message<'static> {
    Message::plain("check.fuzz.broken", "a fuzz target found an input it does not hold, or ran none")
}

/// It is what a finding of cargo fuzz means. A fuzz target is code that is handed random input until something breaks.
pub(crate) const fn fuzz_means() -> Message<'static> {
    Message::plain("check.fuzz.means", "an input a stranger can send panics, trips a sanitizer or takes too long, or a target tested nothing")
}

/// It is what to do about a finding of cargo fuzz. A fuzz target is code that is handed random input until something breaks.
pub(crate) const fn fuzz_todo() -> Message<'static> {
    Message::plain("check.fuzz.todo", "fix what the input in fuzz/artifacts shows, and keep the input as a test")
}

/// It is the title of a check. They are the commands a project runs itself.
pub(crate) const fn title_commands() -> Message<'static> {
    Message::plain("check.title.commands", "The project's commands")
}

/// It is the title of a check. A catalog is a file of the messages a program says to people.
pub(crate) const fn title_catalogs() -> Message<'static> {
    Message::plain("check.title.catalogs", "The catalogs")
}

/// It is the title of a check. A catalog is a file of the messages a program says to people.
pub(crate) const fn title_together() -> Message<'static> {
    Message::plain("check.title.together", "The catalogs together")
}

/// It is the title of a check. A cassette is a recording of requests and answers that a test replays.
pub(crate) const fn title_cassettes() -> Message<'static> {
    Message::plain("check.title.cassettes", "The cassettes")
}

/// It is the title of a check. They are the secrets a job was handed, which are looked for.
pub(crate) const fn title_sought() -> Message<'static> {
    Message::plain("check.title.sought", "The secrets")
}

/// It is the title of a check. A vector is a case every implementation of a component answers alike.
pub(crate) const fn title_vectors() -> Message<'static> {
    Message::plain("check.title.vectors", "Vectors")
}

/// It is the title of a check. It is the installing of the tools the checks run.
pub(crate) const fn title_installing() -> Message<'static> {
    Message::plain("check.title.installing", "Installing")
}

/// It is the title of a check. Coverage is the share of the lines of code that the tests run.
pub(crate) const fn title_coverage() -> Message<'static> {
    Message::plain("check.title.coverage", "Coverage")
}

/// The program is one a check runs. The PATH is the list of directories a program is looked for in, and stays as it is.
pub(crate) fn missing_what(program: &str) -> Message<'_> {
    let english = format!("{program} is on no directory of the PATH");
    Message::new("check.missing.what", english)
        .public("program", program)
}

/// What is the title of a check, such as Spelling.
pub(crate) fn missing_means(what: &dyn Says) -> Message<'_> {
    let english = format!("{what} cannot be checked");
    Message::new("check.missing.means", english)
        .public("what", what.said())
}

/// The program is one a check runs.
pub(crate) fn missing_todo(program: &str) -> Message<'_> {
    let english = format!("install {program}");
    Message::new("check.missing.todo", english)
        .public("program", program)
}

/// A manifest is the list of the tools and the version each is pinned at. The PATH is the list of directories a program is looked for in, and stays as it is.
pub(crate) fn unpinned_what<'m>(program: &'m str, version: &'m str) -> Message<'m> {
    let english = format!("the {program} on the PATH says it is another version than the {version} the manifest pins");
    Message::new("check.unpinned.what", english)
        .public("program", program)
        .public("version", version)
}

/// A checksum tells whether a download is the one that was meant.
pub(crate) const fn unpinned_means() -> Message<'static> {
    Message::plain("check.unpinned.means", "the checksum was of another version's download: the version a tool says it is is what is compared")
}

/// A manifest is the list of the tools and the version each is pinned at.
pub(crate) fn unpinned_todo(program: &str) -> Message<'_> {
    let english = format!("install the {program} the manifest pins");
    Message::new("check.unpinned.todo", english)
        .public("program", program)
}

/// The command is one of the project's own.
pub(crate) fn command_passes(command: &str) -> Message<'_> {
    let english = format!("`{command}` passes");
    Message::new("check.command.passes", english)
        .public("command", command)
}

/// The command is one of the project's own.
pub(crate) fn command_fails(command: &str) -> Message<'_> {
    let english = format!("`{command}` fails");
    Message::new("check.command.fails", english)
        .public("command", command)
}

/// It is what it means that a command of the project's own fails.
pub(crate) const fn command_means() -> Message<'static> {
    Message::plain("check.command.means", "the project's own check of itself does not hold")
}

/// It is what to do about a command of the project's own that fails.
pub(crate) const fn command_todo() -> Message<'static> {
    Message::plain("check.command.todo", "make it pass")
}

/// It is said of a program that was given a time to end within. s is seconds, and stays as it is.
pub(crate) fn late_what(seconds: impl Into<Whole>) -> Message<'static> {
    let seconds: Whole = seconds.into();
    let english = format!("it had not ended after {seconds} s, and was ended");
    Message::new("check.late.what", english)
        .public("seconds", seconds)
}

/// It is what it means that a program did not end in time.
pub(crate) const fn late_means() -> Message<'static> {
    Message::plain("check.late.means", "what it checks is not known: it hangs, or takes longer than it was given")
}

/// It is what to do about a program that did not end in time. --timeout is an option of the command, and stays as it is.
pub(crate) const fn late_todo() -> Message<'static> {
    Message::plain("check.late.todo", "read what it wrote last, and mend what hangs or hand --timeout more seconds")
}

/// .github/workflows is a directory, and stays as it is. It names a program that reads what is in it.
pub(crate) const fn workflows_none() -> Message<'static> {
    Message::plain("check.workflows.none", "the project has no .github/workflows for it to read")
}

/// git tracks the files of a project.
pub(crate) const fn scripts_none() -> Message<'static> {
    Message::plain("check.scripts.none", "git tracks no script")
}

/// git tracks the files of a project.
pub(crate) const fn scripts_unlisted_what() -> Message<'static> {
    Message::plain("check.scripts.unlisted.what", "git cannot list the scripts it tracks")
}

/// It is what it means that git cannot list the scripts.
pub(crate) const fn scripts_unlisted_means() -> Message<'static> {
    Message::plain("check.scripts.unlisted.means", "the scripts are not checked")
}

/// It is what to do where git cannot list the files of a project.
pub(crate) const fn repository_todo() -> Message<'static> {
    Message::plain("check.repository.todo", "run the check in a git repository")
}

/// The suite is the tests of a project.
pub(crate) const fn coverage_unread() -> Message<'static> {
    Message::plain("check.coverage.unread", "the suite failed, so its coverage is not read")
}

/// The suite is the tests of a project. The file is where its report should be.
pub(crate) fn coverage_gone_what(file: &str) -> Message<'_> {
    let english = format!("the suite left no report at {file}");
    Message::new("check.coverage.gone.what", english)
        .private("file", file)
}

/// It is what it means that there is no report.
pub(crate) const fn coverage_gone_means() -> Message<'static> {
    Message::plain("check.coverage.gone.means", "its coverage cannot be read")
}

/// lcov is a format, and --report an option of the command. Both stay as they are.
pub(crate) const fn coverage_gone_todo() -> Message<'static> {
    Message::plain("check.coverage.gone.todo", "write the lcov report where --report names it")
}

/// The suite is the tests of a project. The floor is a number from 0 to 100.
pub(crate) fn coverage_holds(floor: &str) -> Message<'_> {
    let english = format!("the suite runs at least {floor}% of the lines");
    Message::new("check.coverage.holds", english)
        .public("floor", floor)
}

/// The suite is the tests of a project. The floor is a number from 0 to 100.
pub(crate) fn coverage_below_what(floor: &str) -> Message<'_> {
    let english = format!("the suite runs less than {floor}% of the lines");
    Message::new("check.coverage.below.what", english)
        .public("floor", floor)
}

/// It is what it means that the tests run too few lines.
pub(crate) const fn coverage_below_means() -> Message<'static> {
    Message::plain("check.coverage.below.means", "a line no test runs is a line no test holds to what it should do")
}

/// It is what to do where the tests run too few lines.
pub(crate) const fn coverage_below_todo() -> Message<'static> {
    Message::plain("check.coverage.below.todo", "test each line named, or remove it")
}

/// The component is the name of a part, such as redact.
pub(crate) fn vectors_holds(component: &str) -> Message<'_> {
    let english = format!("the runner answers every vector of {component}");
    Message::new("check.vectors.holds", english)
        .public("component", component)
}

/// The component is the name of a part, such as redact.
pub(crate) fn vectors_broken_what(component: &str) -> Message<'_> {
    let english = format!("the runner does not answer the vectors of {component} as they say");
    Message::new("check.vectors.broken.what", english)
        .public("component", component)
}

/// vectors/README.md is a file, and stays as it is.
pub(crate) const fn vectors_broken_means() -> Message<'static> {
    Message::plain("check.vectors.broken.means", "the project gives another answer than every other implementation of the component, or reports what it ran otherwise than vectors/README.md says")
}

/// A case is one vector.
pub(crate) const fn vectors_broken_todo() -> Message<'static> {
    Message::plain("check.vectors.broken.todo", "make each case named pass, and report every case once")
}

/// The tool is the name of a program.
pub(crate) fn install_holds(tool: &str) -> Message<'_> {
    let english = format!("{tool} is installed at its pin");
    Message::new("check.install.holds", english)
        .public("tool", tool)
}

/// The tool is the name of a program.
pub(crate) fn install_broken_what(tool: &str) -> Message<'_> {
    let english = format!("{tool} cannot be installed at its pin");
    Message::new("check.install.broken.what", english)
        .public("tool", tool)
}

/// jq, curl and tar are programs, and SHA-256 is a kind of checksum. The PATH is the list of directories a program is looked for in, and stays as it is.
pub(crate) const fn install_broken_means() -> Message<'static> {
    Message::plain("check.install.broken.means", "jq, curl or tar is not on the PATH, the manifest names no such tool, the download failed, or what was downloaded is not what the pin's SHA-256 says")
}

/// A release asset is the file a tool is downloaded as. The PATH is the list of directories a program is looked for in, and stays as it is.
pub(crate) const fn install_broken_todo() -> Message<'static> {
    Message::plain("check.install.broken.todo", "put on the PATH what the output names, name a tool the manifest pins, or pin the release asset it names")
}

/// git tracks the files of a project. messages/catalog.toml is a file, and stays as it is.
pub(crate) const fn catalogs_none() -> Message<'static> {
    Message::plain("check.catalogs.none", "git knows no messages/catalog.toml in the project")
}

/// It is said of the English texts that several catalogs share.
pub(crate) const fn catalogs_agree() -> Message<'static> {
    Message::plain("check.catalogs.agree", "each English text is said one way in each language")
}

/// It is said of texts that are the same in English, and not in another language.
pub(crate) fn catalogs_differ_what(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.get() == 1 {
        format!("{count} place of one English said two ways")
    } else {
        format!("{count} places of one English said two ways")
    };
    Message::new("check.catalogs.differ.what", english)
        .public("count", count)
}

/// It is what it means that one English text is translated in two ways.
pub(crate) const fn catalogs_differ_means() -> Message<'static> {
    Message::plain("check.catalogs.differ.means", "a person reads another sentence for the same thing, by which part of the program said it")
}

/// catalog.toml is a file, and stays as it is.
pub(crate) const fn catalogs_differ_todo() -> Message<'static> {
    Message::plain("check.catalogs.differ.todo", "translate each as the other catalog does, or keep the pair apart in catalog.toml and say why")
}

/// git tracks the files of a project.
pub(crate) const fn catalogs_unlisted_what() -> Message<'static> {
    Message::plain("check.catalogs.unlisted.what", "git cannot list the project's catalogs")
}

/// It is what it means that git cannot list the catalogs.
pub(crate) const fn catalogs_unlisted_means() -> Message<'static> {
    Message::plain("check.catalogs.unlisted.means", "no message is checked")
}

/// It is said of a whole catalog.
pub(crate) const fn catalog_holds() -> Message<'static> {
    Message::plain("check.catalog.holds", "every message holds in every language")
}

/// It is said of a whole catalog.
pub(crate) fn catalog_faulty_what(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.get() == 1 {
        format!("{count} place of what the catalog says is wrong")
    } else {
        format!("{count} places of what the catalog says is wrong")
    };
    Message::new("check.catalog.faulty.what", english)
        .public("count", count)
}

/// It is what it means that a message is wrong.
pub(crate) const fn catalog_faulty_means() -> Message<'static> {
    Message::plain("check.catalog.faulty.means", "a person would be told something else than was meant, or nothing")
}

/// It is what to do about a message that is wrong.
pub(crate) const fn catalog_faulty_todo() -> Message<'static> {
    Message::plain("check.catalog.faulty.todo", "correct each place named")
}

/// It is said of messages that are not translated yet, or whose English changed.
pub(crate) fn catalog_left_what(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.get() == 1 {
        format!("{count} place left to a translator")
    } else {
        format!("{count} places left to a translator")
    };
    Message::new("check.catalog.left.what", english)
        .public("count", count)
}

/// It is what it means that a message is not translated yet.
pub(crate) const fn catalog_left_means() -> Message<'static> {
    Message::plain("check.catalog.left.means", "each is shown in English until it is done")
}

/// A translation is stale where its English changed after it was made.
pub(crate) const fn catalog_left_todo() -> Message<'static> {
    Message::plain("check.catalog.left.todo", "translate what is missing or stale, and have a reader of the language approve it")
}

/// It is said of a file that is not written as a catalog is.
pub(crate) const fn catalog_unread_what() -> Message<'static> {
    Message::plain("check.catalog.unread.what", "the catalog cannot be read")
}

/// It is what it means that a catalog cannot be read.
pub(crate) const fn catalog_unread_means() -> Message<'static> {
    Message::plain("check.catalog.unread.means", "none of its messages is checked")
}

/// It is what to do about a catalog that cannot be read.
pub(crate) const fn catalog_unread_todo() -> Message<'static> {
    Message::plain("check.catalog.unread.todo", "correct the file where it says")
}

/// An id is the name of a message, which stays once it is given. Since is a commit or a tag.
pub(crate) fn catalog_dropped_what(since: &str) -> Message<'_> {
    let english = format!("an id the catalog had at {since} is listed nowhere");
    Message::new("check.catalog.dropped.what", english)
        .public("since", since)
}

/// An id is the name of a message, which stays once it is given.
pub(crate) const fn catalog_dropped_means() -> Message<'static> {
    Message::plain("check.catalog.dropped.means", "a log or an older client may hold an id nothing explains")
}

/// catalog.toml is a file and `[retired]` a part of it, and both stay as they are. A successor is the message that took its place.
pub(crate) const fn catalog_dropped_todo() -> Message<'static> {
    Message::plain("check.catalog.dropped.todo", "list each under [retired] in catalog.toml, with its successor")
}

/// Since is a commit or a tag.
pub(crate) fn catalog_before_what(since: &str) -> Message<'_> {
    let english = format!("the catalog cannot be read as it was at {since}");
    Message::new("check.catalog.before.what", english)
        .public("since", since)
}

/// An id is the name of a message, which stays once it is given.
pub(crate) const fn catalog_before_means() -> Message<'static> {
    Message::plain("check.catalog.before.means", "whether an id was dropped since is not known")
}

/// --since is an option of the command, and stays as it is.
pub(crate) const fn catalog_before_todo() -> Message<'static> {
    Message::plain("check.catalog.before.todo", "name a later commit after --since")
}

/// git keeps every earlier version of a file.
pub(crate) const fn catalog_unasked_what() -> Message<'static> {
    Message::plain("check.catalog.unasked.what", "git cannot read the catalog as it was")
}

/// --since is an option of the command, and stays as it is.
pub(crate) const fn catalog_unasked_todo() -> Message<'static> {
    Message::plain("check.catalog.unasked.todo", "fetch the commit named after --since, with its tag")
}

/// The catalog names the files its code is written to.
pub(crate) const fn code_outside_what() -> Message<'static> {
    Message::plain("check.code.outside.what", "the catalog names a file of code that is not the project's")
}

/// It is what it means that a file is outside the project.
pub(crate) const fn code_outside_means() -> Message<'static> {
    Message::plain("check.code.outside.means", "the file is neither read nor written")
}

/// A link is a file that stands for another.
pub(crate) const fn code_outside_todo() -> Message<'static> {
    Message::plain("check.code.outside.todo", "name a file of the repository that is no link, from the directory above the catalog")
}

/// The code of the messages is written by the command from the catalog.
pub(crate) const fn code_theirs_what() -> Message<'static> {
    Message::plain("check.code.theirs.what", "a file the code of the messages goes to was not written from a catalog")
}

/// It is what it means that a file was written by somebody else.
pub(crate) const fn code_theirs_means() -> Message<'static> {
    Message::plain("check.code.theirs.means", "it is left as it is, and the code is not written")
}

/// catalog.toml is a file, and stays as it is.
pub(crate) const fn code_theirs_todo() -> Message<'static> {
    Message::plain("check.code.theirs.todo", "name another file in catalog.toml, or empty this one if nobody needs it")
}

/// The code of the messages is written by the command from the catalog.
pub(crate) const fn code_unwritten_what() -> Message<'static> {
    Message::plain("check.code.unwritten.what", "the code of the messages cannot be written")
}

/// It is what it means that the code could not be written.
pub(crate) const fn code_unwritten_means() -> Message<'static> {
    Message::plain("check.code.unwritten.means", "the code says something else than the catalog")
}

/// The command is this program.
pub(crate) const fn code_unwritten_todo() -> Message<'static> {
    Message::plain("check.code.unwritten.todo", "make the file one the command may write")
}

/// The code of the messages is written by the command from the catalog.
pub(crate) const fn code_edited_what() -> Message<'static> {
    Message::plain("check.code.edited.what", "the code beside the catalog is not what its messages are written as")
}

/// It is what it means that the code was not written from the catalog.
pub(crate) const fn code_edited_means() -> Message<'static> {
    Message::plain("check.code.edited.means", "the program says something else than the catalog")
}

/// The command in backquotes stays as it is.
pub(crate) const fn code_edited_todo() -> Message<'static> {
    Message::plain("check.code.edited.todo", "run `lunarlight-check messages --write`, and commit what it writes")
}

/// The variables are names of settings of the job, split by commas.
pub(crate) fn cassettes_unsought_what(variables: &str) -> Message<'_> {
    let english = format!("{variables} holds no secret that can be looked for");
    Message::new("check.cassettes.unsought.what", english)
        .public("variables", variables)
}

/// A fork is a copy of the project of somebody else, whose job is handed no secret.
pub(crate) const fn cassettes_unsought_means() -> Message<'static> {
    Message::plain("check.cassettes.unsought.means", "no cassette is read for it: a job that is not handed the secret, as one of a fork, cannot prove the cassettes hold none")
}

/// The job is the run of the checks.
pub(crate) const fn cassettes_unsought_todo() -> Message<'static> {
    Message::plain("check.cassettes.unsought.todo", "hand the job the secret under that name")
}

/// .cassette and .json are the ends of a file's name, and stay as they are.
pub(crate) fn cassettes_none(directory: &str) -> Message<'_> {
    let english = format!("git knows no .cassette or .json file below {directory}");
    Message::new("check.cassettes.none", english)
        .private("directory", directory)
}

/// The count is of the cassettes read.
pub(crate) fn cassettes_hold(count: impl Into<Whole>, directory: &str) -> Message<'_> {
    let count: Whole = count.into();
    let english = format!("no cassette of the {count} below {directory} holds a secret");
    Message::new("check.cassettes.hold", english)
        .public("count", count)
        .private("directory", directory)
}

/// A place is a file, and where in it.
pub(crate) fn cassettes_leak_what(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.get() == 1 {
        format!("{count} place in a cassette holds a secret, or cannot be read")
    } else {
        format!("{count} places in the cassettes hold a secret, or cannot be read")
    };
    Message::new("check.cassettes.leak.what", english)
        .public("count", count)
}

/// It is what it means that a cassette holds a secret.
pub(crate) const fn cassettes_leak_means() -> Message<'static> {
    Message::plain("check.cassettes.leak.means", "a cassette is committed, where anyone who can read the repository reads what it holds")
}

/// A scrubber takes the secrets out of a recording as it is made.
pub(crate) const fn cassettes_leak_todo() -> Message<'static> {
    Message::plain("check.cassettes.leak.todo", "revoke each credential found and issue a new one, then record the cassette again with the secret handed to its scrubber, or take the value out by hand")
}

/// git tracks the files of a project.
pub(crate) const fn cassettes_unlisted_what() -> Message<'static> {
    Message::plain("check.cassettes.unlisted.what", "git cannot list the project's cassettes")
}

/// It is what it means that git cannot list the cassettes.
pub(crate) const fn cassettes_unlisted_means() -> Message<'static> {
    Message::plain("check.cassettes.unlisted.means", "no cassette is looked through")
}
