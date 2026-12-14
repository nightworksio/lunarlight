//! A CI run, or one of its jobs, started again: GitHub's workflow runs,
//! GitLab's pipelines and Forgejo's runs.

use lunarlight_http::Method;

use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::repository::{Repository, numbered};
use crate::single::Acting;

impl Repository {
    /// The flow that starts every job of the run `id` again: GitHub's
    /// workflow run, or Forgejo's, once it has ended.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab, which starts a pipeline's failed
    /// and cancelled jobs again but not those that passed, as
    /// [`rerun_failed`](Self::rerun_failed) asks, and [`Kind::BadName`]
    /// where `id` is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn rerun(&self, id: u64) -> Result<Acting, Error> {
        let id = numbered(id)?;
        match self.forge() {
            Forge::GitHub | Forge::Forgejo => Ok(self.act(&format!("/actions/runs/{id}/rerun"))),
            Forge::GitLab => Err(Error::new(Kind::Unsupported)),
        }
    }

    /// The flow that starts the jobs of the run `id` that failed again,
    /// with the jobs that depend on them: GitHub's `rerun-failed-jobs`, and
    /// GitLab's retry of a pipeline, which starts its cancelled jobs again
    /// too.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on Forgejo, which starts a whole run again or
    /// one job, and [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn rerun_failed(&self, id: u64) -> Result<Acting, Error> {
        let id = numbered(id)?;
        match self.forge() {
            Forge::GitHub => Ok(self.act(&format!("/actions/runs/{id}/rerun-failed-jobs"))),
            Forge::GitLab => Ok(self.act(&format!("/pipelines/{id}/retry"))),
            Forge::Forgejo => Err(Error::new(Kind::Unsupported)),
        }
    }

    /// The flow that starts the job `id` again, with the jobs that depend
    /// on it on GitHub and Forgejo: a job is named by its id in the
    /// repository on each, as GitHub's `actions/jobs/{id}/rerun`, GitLab's
    /// `jobs/{id}/retry` and Forgejo's `actions/jobs/{id}/rerun` name it.
    /// A Gitea names a job below its run, and answers this one as not
    /// there.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn rerun_job(&self, id: u64) -> Result<Acting, Error> {
        let id = numbered(id)?;
        Ok(self.act(&match self.forge() {
            Forge::GitLab => format!("/jobs/{id}/retry"),
            Forge::GitHub | Forge::Forgejo => format!("/actions/jobs/{id}/rerun"),
        }))
    }

    /// The flow that posts to `tail` below it, with no body.
    fn act(&self, tail: &str) -> Acting {
        let request = self.api().request(Method::Post, self.below(tail));
        Acting::new(self.forge(), request)
    }
}

#[cfg(test)]
mod tests {
    use crate::api::Api;
    use crate::error::Kind;
    use crate::repository::MOST_NUMBER;
    use crate::testing::{answered, first, shown};

    #[test]
    fn each_forge_starts_its_runs_and_jobs_again_its_own_way() {
        let github = Api::github().repository("a/b").unwrap();
        let gitlab = Api::gitlab().project(7).unwrap();
        let forgejo = Api::codeberg().repository("a/b").unwrap();
        let asked = |flow| shown(&first(flow)).0;
        assert_eq!(
            asked(github.rerun(5).unwrap()),
            "https://api.github.com/repos/a/b/actions/runs/5/rerun"
        );
        assert_eq!(
            asked(forgejo.rerun(5).unwrap()),
            "https://codeberg.org/api/v1/repos/a/b/actions/runs/5/rerun"
        );
        assert_eq!(
            asked(github.rerun_failed(5).unwrap()),
            "https://api.github.com/repos/a/b/actions/runs/5/rerun-failed-jobs"
        );
        assert_eq!(
            asked(gitlab.rerun_failed(5).unwrap()),
            "https://gitlab.com/api/v4/projects/7/pipelines/5/retry"
        );
        assert_eq!(
            asked(github.rerun_job(9).unwrap()),
            "https://api.github.com/repos/a/b/actions/jobs/9/rerun"
        );
        assert_eq!(
            asked(gitlab.rerun_job(9).unwrap()),
            "https://gitlab.com/api/v4/projects/7/jobs/9/retry"
        );
        assert_eq!(
            asked(forgejo.rerun_job(9).unwrap()),
            "https://codeberg.org/api/v1/repos/a/b/actions/jobs/9/rerun"
        );
        let request = first(github.rerun(5).unwrap());
        assert_eq!(request.method.as_str(), "POST");
        assert_eq!(request.body, b"");
        assert_eq!(gitlab.rerun(5).unwrap_err().reason(), Kind::Unsupported);
        let unfailed = forgejo.rerun_failed(5).unwrap_err();
        assert_eq!(unfailed.reason(), Kind::Unsupported);
        for past in [
            github.rerun(MOST_NUMBER + 1),
            github.rerun_failed(MOST_NUMBER + 1),
            github.rerun_job(MOST_NUMBER + 1),
        ] {
            assert_eq!(past.unwrap_err().reason(), Kind::BadName);
        }
    }

    #[test]
    fn a_run_started_again_is_done_or_refused_as_the_forge_answers() {
        let github = Api::github().repository("a/b").unwrap();
        assert_eq!(answered(github.rerun(5).unwrap(), 201, "").unwrap(), ());
        assert_eq!(answered(github.rerun(5).unwrap(), 204, "").unwrap(), ());
        let missing = answered(github.rerun(5).unwrap(), 404, "{}").unwrap_err();
        assert_eq!(
            (missing.reason(), missing.status()),
            (Kind::Missing, Some(404))
        );
        let refused = answered(github.rerun(5).unwrap(), 403, "{}").unwrap_err();
        assert_eq!(refused.reason(), Kind::Forbidden);
        let running = answered(github.rerun(5).unwrap(), 409, "{}").unwrap_err();
        assert_eq!(running.reason(), Kind::Answered);
    }
}
