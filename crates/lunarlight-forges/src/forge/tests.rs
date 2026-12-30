use super::*;

#[test]
fn each_forge_is_found_again_by_its_name_alone() {
    let names: Vec<&str> = Forge::ALL.iter().map(|forge| forge.name()).collect();
    assert_eq!(names, ["github", "gitlab", "forgejo"]);
    for forge in Forge::ALL {
        assert_eq!(Forge::named(forge.name()), Some(forge));
    }
    for unknown in ["gitea", "GitHub", "", "github "] {
        assert_eq!(Forge::named(unknown), None, "{unknown}");
    }
}

#[test]
fn a_forge_is_shown_by_its_own_spelling() {
    let shown: Vec<String> = Forge::ALL.iter().map(ToString::to_string).collect();
    assert_eq!(shown, ["GitHub", "GitLab", "Forgejo"]);
}
