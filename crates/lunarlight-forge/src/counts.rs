//! How many issues are open, closed and in all, of a GitLab project or
//! group, in a milestone.

use lunarlight_http::Method;
use serde::Deserialize;

use crate::answer::{Counted, json};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::owner::Owner;
use crate::repository::{Repository, queried};
use crate::single::Get;

/// How many issues a milestone holds, as GitLab counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IssueCounts {
    open: u64,
    closed: u64,
    all: u64,
}

impl IssueCounts {
    /// How many are open.
    #[must_use]
    pub const fn open(&self) -> u64 {
        self.open
    }

    /// How many are closed.
    #[must_use]
    pub const fn closed(&self) -> u64 {
        self.closed
    }

    /// How many there are in all, as GitLab counts them: it counts them
    /// apart, and says it.
    #[must_use]
    pub const fn all(&self) -> u64 {
        self.all
    }
}

/// GitLab's counts, as its statistics of issues write them.
#[derive(Deserialize)]
struct Counts {
    opened: Counted,
    closed: Counted,
    all: Counted,
}

/// What GitLab's statistics of issues count.
#[derive(Deserialize)]
struct Counting {
    counts: Counts,
}

/// GitLab's statistics of issues.
#[derive(Deserialize)]
struct Statistics {
    statistics: Counting,
}

/// The counts GitLab answered.
fn counted(_forge: Forge, body: &[u8]) -> Result<Option<IssueCounts>, Error> {
    let Counts {
        opened: Counted(open),
        closed: Counted(closed),
        all: Counted(all),
    } = json::<Statistics>(body)?.statistics.counts;
    Ok(Some(IssueCounts { open, closed, all }))
}

/// The tail of the query of the counts of the issues in the milestone
/// titled `title`.
///
/// # Errors
///
/// [`Kind::BadName`] where `title` is empty or longer than is read.
fn statistics(title: &str) -> Result<String, Error> {
    Ok(format!("/issues_statistics?milestone={}", queried(title)?))
}

impl Repository {
    /// The flow that counts the issues of a GitLab project in its
    /// milestone titled `title`, which GitLab names a milestone by in a
    /// query: or nothing where there is no such project, or none the token
    /// is shown. GitHub and Forgejo count a milestone's issues in the
    /// milestone itself, as [`Milestone::open_issues`](crate::Milestone::open_issues)
    /// reads them.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, and [`Kind::BadName`]
    /// where `title` is empty or longer than is read.
    pub fn issue_counts(&self, title: &str) -> Result<Get<IssueCounts>, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        Ok(Get::new(
            self.forge(),
            self.get(&statistics(title)?),
            counted,
        ))
    }
}

impl Owner {
    /// The flow that counts the issues of every project of a GitLab group
    /// in its milestone titled `title`: or nothing where there is no such
    /// group, or none the token is shown.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where it is no GitLab group, and
    /// [`Kind::BadName`] where `title` is empty or longer than is read.
    pub fn issue_counts(&self, title: &str) -> Result<Get<IssueCounts>, Error> {
        let url = self.group_url(&statistics(title)?)?;
        let request = self.api().request(Method::Get, url);
        Ok(Get::new(Forge::GitLab, request, counted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Api;
    use crate::testing::{answered, first, shown};

    const COUNTED: &str = r#"{"statistics": {"counts": {"all": 12, "closed": 5, "opened": 7}}}"#;

    #[test]
    fn a_milestone_s_issues_are_counted_by_its_title() {
        let project = Api::gitlab().repository("g/p").unwrap();
        let counting = project.issue_counts("1.0 beta").unwrap();
        assert_eq!(
            shown(&first(counting)).0,
            "https://gitlab.com/api/v4/projects/g%2Fp/issues_statistics?milestone=1.0+beta"
        );
        let counts = answered(project.issue_counts("1.0").unwrap(), 200, COUNTED)
            .unwrap()
            .unwrap();
        assert_eq!((counts.open(), counts.closed(), counts.all()), (7, 5, 12));
        assert_eq!(
            answered(project.issue_counts("1.0").unwrap(), 404, "").unwrap(),
            None
        );
        let refused = answered(project.issue_counts("1.0").unwrap(), 200, "{}").unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed);
        assert_eq!(
            project.issue_counts("").unwrap_err().reason(),
            Kind::BadName
        );
        for api in [Api::github(), Api::codeberg()] {
            let repository = api.repository("a/b").unwrap();
            let refused = repository.issue_counts("1.0").unwrap_err();
            assert_eq!(refused.reason(), Kind::Unsupported);
        }
    }

    #[test]
    fn a_group_s_issues_are_counted_too() {
        let group = Api::gitlab().organization("g").unwrap();
        assert_eq!(
            shown(&first(group.issue_counts("1.0").unwrap())).0,
            "https://gitlab.com/api/v4/groups/g/issues_statistics?milestone=1.0"
        );
        let counts = answered(group.issue_counts("1.0").unwrap(), 200, COUNTED)
            .unwrap()
            .unwrap();
        assert_eq!(counts.all(), 12);
        for owner in [
            Api::gitlab().user("root").unwrap(),
            Api::github().organization("acme").unwrap(),
        ] {
            let refused = owner.issue_counts("1.0").unwrap_err();
            assert_eq!(refused.reason(), Kind::Unsupported);
        }
        let refused = group.issue_counts("").unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName);
    }
}
