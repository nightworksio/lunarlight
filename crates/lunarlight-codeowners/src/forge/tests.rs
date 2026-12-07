use super::*;

#[test]
fn each_forge_looks_in_its_own_places_in_its_own_order() {
    assert_eq!(
        Forge::GitHub.places(),
        [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"]
    );
    assert_eq!(
        Forge::GitLab.places(),
        ["CODEOWNERS", "docs/CODEOWNERS", ".gitlab/CODEOWNERS"]
    );
    assert_eq!(
        Forge::Forgejo.places(),
        [
            "CODEOWNERS",
            "docs/CODEOWNERS",
            ".gitea/CODEOWNERS",
            ".forgejo/CODEOWNERS"
        ]
    );
}

#[test]
fn a_forge_is_shown_by_its_own_spelling() {
    let shown: Vec<String> = Forge::ALL.iter().map(ToString::to_string).collect();
    assert_eq!(shown, ["GitHub", "GitLab", "Forgejo"]);
}
