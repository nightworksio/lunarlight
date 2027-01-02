//! The language the command speaks: what a person reads is in it, and what
//! a program reads is the same in each.

use lunarlight_check::{SPOKEN, UNREAD};

use crate::project::Project;

/// A command that passes, whatever the machine holds, and one that fails.
const ASKED: [&str; 7] = [
    "smoke",
    "--no-typos",
    "--no-workflows",
    "--sarif",
    "smoke.sarif",
    "--code-quality",
    "quality.json",
];

/// [`ASKED`] with `more` before the commands, in a job of `ci`: the code the
/// run ends with, and what it wrote to its output, its SARIF log and its Code
/// Quality report.
fn ran(project: &Project, more: &[&str], ci: &[(&str, &str)]) -> (u8, [String; 3]) {
    let arguments = [&ASKED[..], more, &["--", "true", "exit 3"]].concat();
    let answer = project.run(&arguments, ci);
    assert_eq!(answer.err, "");
    let written = [
        answer.out,
        project.read("smoke.sarif"),
        project.read("quality.json"),
    ];
    (answer.code, written)
}

/// Every value of the key `key` in `json`, as it is written.
fn values<'j>(json: &'j str, key: &str) -> Vec<&'j str> {
    let key = format!("\"{key}\":\"");
    json.split(&key)
        .skip(1)
        .filter_map(|after| after.split('"').next())
        .collect()
}

#[test]
fn a_report_is_in_the_language_asked_for_and_reads_alike_to_a_program() {
    let project = Project::new("language");
    let (code, [english, sarif, quality]) = ran(&project, &[], &[]);
    let (coded, [dutch, sarif_told, quality_told]) = ran(&project, &["--language", "nl"], &[]);
    assert!(english.contains("`true` passes"), "{english}");
    assert!(english.contains("make it pass"), "{english}");
    assert!(dutch.contains("`true` slaagt"), "{dutch}");
    assert!(dutch.contains("`exit 3` mislukt"), "{dutch}");
    assert!(dutch.contains("zorg dat die slaagt"), "{dutch}");
    assert!(!dutch.contains("make it pass"), "{dutch}");
    assert!(english.contains("  what:"), "{english}");
    assert!(dutch.contains("  wat:"), "{dutch}");
    assert!(!dutch.contains("  what:"), "{dutch}");
    assert!(sarif_told.contains("`exit 3` mislukt"), "{sarif_told}");
    assert!(quality_told.contains("`exit 3` mislukt"), "{quality_told}");
    assert_eq!((code, coded), (1, 1));
    for (one, other, key) in [
        (&sarif, &sarif_told, "ruleId"),
        (&sarif, &sarif_told, "primaryLocationLineHash"),
        (&quality, &quality_told, "check_name"),
        (&quality, &quality_told, "fingerprint"),
    ] {
        assert_ne!(values(one, key), Vec::<&str>::new(), "{key}");
        assert_eq!(values(one, key), values(other, key), "{key}");
    }
}

#[test]
fn the_variable_names_the_language_where_no_option_does_and_the_machine_s_never() {
    let project = Project::new("language-variable");
    let out = |more: &[&str], ci: &[(&str, &str)]| {
        let (_, [out, ..]) = ran(&project, more, ci);
        out
    };
    let dutch = out(&[], &[(SPOKEN, "nl")]);
    assert!(dutch.contains("`true` slaagt"), "{dutch}");
    let english = out(&["--language", "en"], &[(SPOKEN, "nl")]);
    assert!(english.contains("`true` passes"), "{english}");
    let machine = out(&[], &[("LANG", "nl_NL.UTF-8"), ("LC_ALL", "nl_NL.UTF-8")]);
    assert!(machine.contains("`true` passes"), "{machine}");
}

#[test]
fn a_summary_is_in_the_language_too() {
    let project = Project::new("language-summary");
    let summary = project.root.join(".tmp/summary.md").display().to_string();
    let ci = [
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_STEP_SUMMARY", summary.as_str()),
    ];
    let (_, [out, ..]) = ran(&project, &["--language", "nl"], &ci);
    let written = project.read(".tmp/summary.md");
    assert!(written.contains("mislukt"), "{written}");
    assert!(out.contains("::error"), "{out}");
}

#[test]
fn why_a_run_cannot_be_is_in_the_language_asked_for() {
    let project = Project::new("language-refused");
    for (arguments, ci, why) in [
        (
            &["lint", "--language", "nl"][..],
            &[][..],
            "lunarlight-check: `lint` is geen groep controles die dit kent\n\
             gebruik: lunarlight-check <groep> [--manifest <bestand>]",
        ),
        (
            &["smoke", "--manifest", "nowhere.json"],
            &[(SPOKEN, "nl")],
            "lunarlight-check: ./nowhere.json kan niet worden gelezen: ",
        ),
        (
            &["vectors", "--language", "nl"],
            &[],
            "lunarlight-check: `vectors` krijgt geen --runner\ngebruik: ",
        ),
        (
            &["smoke", "--language", "de"],
            &[],
            "lunarlight-check: `de` is no language this speaks: it speaks `en` and `nl`\nusage: ",
        ),
        (
            &["smoke"],
            &[(SPOKEN, "de")],
            "lunarlight-check: `de` is no language this speaks: it speaks `en` and `nl`\nusage: ",
        ),
        (
            &["lint", "--language", "de"],
            &[],
            "lunarlight-check: `lint` is no tier this checks\nusage: ",
        ),
    ] {
        let answer = project.run(arguments, ci);
        assert_eq!(
            (answer.code, answer.out.as_str()),
            (UNREAD, ""),
            "{arguments:?}"
        );
        let said = answer.err.replace(&project.root.display().to_string(), ".");
        assert!(said.starts_with(why), "{said}");
    }
}
