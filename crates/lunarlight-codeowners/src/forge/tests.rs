use super::*;

#[test]
fn each_forge_looks_in_its_own_places_in_its_own_order() {
    assert_eq!(
        places(Forge::GitHub),
        [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"]
    );
    assert_eq!(
        places(Forge::GitLab),
        ["CODEOWNERS", "docs/CODEOWNERS", ".gitlab/CODEOWNERS"]
    );
    assert_eq!(
        places(Forge::Forgejo),
        [
            "CODEOWNERS",
            "docs/CODEOWNERS",
            ".gitea/CODEOWNERS",
            ".forgejo/CODEOWNERS"
        ]
    );
}
