//! A GitHub branch moved to any commit, but only from the commit its caller
//! names: the compare-and-swap of a branch a caller keeps of its own.
//!
//! [`Repository::move_branch`] with `force` moves a branch wherever it is,
//! over whatever another writer moved it to since the caller read it. Its
//! REST request has no member a branch is compared by. GitHub's GraphQL
//! `updateRefs` has one, `beforeOid`
//! (<https://docs.github.com/en/graphql/reference/mutations#updaterefs>),
//! and GitHub compares it as it moves the branch, so nothing written in
//! between is lost. GitLab and Forgejo move no branch at all.

use lunarlight_http::{Flow, Request, Response, Step};

use super::{Committed, moving};
use crate::api::github_alone;
use crate::branch::{branch_name, full_sha};
use crate::error::{Error, Kind};
use crate::repository::Repository;

/// Where the flow stands.
#[derive(Debug)]
enum Stage {
    /// The repository's node id and the branch's commit asked for.
    Read,
    /// The branch asked to move.
    Move,
    /// The branch read again, after an answer that did not say it moved.
    Unsaid(Error),
}

/// The flow that moves a GitHub branch from the commit its caller names, to
/// any commit, in two requests of the GraphQL API: one that reads the
/// repository's node id and where the branch is, and one that moves it
/// from that commit alone.
///
/// Its read may be sent again; its move is not said to be repeatable.
#[derive(Debug)]
pub struct MovingFrom {
    repository: Repository,
    branch: String,
    from: String,
    to: String,
    stage: Stage,
}

impl Flow for MovingFrom {
    type Output = Committed;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stage = Stage::Read;
        moving::reading(&self.repository, &self.branch)
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where the branch is not at the commit named, as it
    /// is read or as GitHub compares it, and [`Kind::Missing`] where the
    /// repository or the branch is not there; [`Kind::Declined`] where
    /// GitHub refuses to move the branch for another reason, such as a rule
    /// of it, saying what GitHub said; and as the forge refuses a request.
    ///
    /// An answer to the move that says neither is no proof that the branch
    /// did not move, so the branch is read after it: at the commit it was
    /// moved to, the move is done; at the commit it was moved from, the
    /// answer stands as its error, and the caller reads the branch again to
    /// know, as GitHub may answer a read as the branch was before a move
    /// it has just made.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        match std::mem::replace(&mut self.stage, Stage::Read) {
            Stage::Read => {
                let (id, at) = moving::standing_at(&response)?;
                match at {
                    None => return Err(Error::new(Kind::Missing)),
                    Some(at) if at != self.from => return Err(Error::new(Kind::Conflict)),
                    Some(_) => {}
                }
                self.stage = Stage::Move;
                let (from, to) = (self.from.as_str(), self.to.as_str());
                let request = moving::moved(&self.repository, &id, &self.branch, (from, to), true);
                Ok(Step::Send(request))
            }
            Stage::Move => {
                let Some(unsaid) = moving::unsaid(&response) else {
                    return Ok(Step::Done(Committed {
                        commit: self.to.clone(),
                    }));
                };
                self.stage = Stage::Unsaid(unsaid);
                Ok(Step::Send(moving::reading(&self.repository, &self.branch)))
            }
            Stage::Unsaid(unsaid) => {
                let to = self.to.clone();
                moving::settled(&self.from, to, unsaid, &response).map(Step::Done)
            }
        }
    }
}

impl Repository {
    /// The flow that moves the GitHub branch `name` to the commit `to`, any
    /// commit, and only where it is still at the commit `from`: the
    /// compare-and-swap that sets a branch a caller keeps back, or on,
    /// without writing over a commit another writer moved it to since the
    /// caller read it at `from`. Both are full shas. It answers the commit
    /// the branch was moved to.
    ///
    /// GitHub compares the branch as it moves it, so no write in between
    /// is lost. GitLab and Forgejo move no branch, as
    /// [`move_branch`](Self::move_branch) says.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo; [`Kind::BadName`] where
    /// `name` is no name git gives a branch, as `git check-ref-format
    /// --branch` holds one, or is longer than is read, or `from` or `to` is
    /// not a full sha in lower case.
    pub fn move_branch_from(&self, name: &str, from: &str, to: &str) -> Result<MovingFrom, Error> {
        github_alone(self.forge())?;
        branch_name(name)?;
        if !full_sha(from) || !full_sha(to) {
            return Err(Error::new(Kind::BadName));
        }
        Ok(MovingFrom {
            repository: self.clone(),
            branch: name.to_owned(),
            from: from.to_owned(),
            to: to.to_owned(),
            stage: Stage::Read,
        })
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::exchange::{self, response};

    use super::*;
    use crate::api::Api;
    use crate::testing::{asked, shown};

    const FROM: &str = "1111111111111111111111111111111111111111";
    const TO: &str = "2222222222222222222222222222222222222222";
    const ELSE: &str = "3333333333333333333333333333333333333333";

    fn at(oid: &str) -> String {
        format!(
            r#"{{"data": {{"repository": {{"id": "R_1", "ref": {{"target": {{"oid": "{oid}"}}}}}}}}}}"#
        )
    }

    const MOVED: &str = r#"{"data": {"updateRefs": {"clientMutationId": null}}}"#;
    const FAILED: &str = r#"{"data": {"updateRefs": null}, "errors": [{"type": "UNPROCESSABLE", "path": ["updateRefs"], "message": "Reference update failed"}]}"#;

    fn moving() -> MovingFrom {
        let repository = Api::github().repository("a/b").unwrap();
        repository.move_branch_from("state", FROM, TO).unwrap()
    }

    fn ran(answers: &[(u16, String)]) -> (usize, Result<String, Kind>) {
        let answers: Vec<(u16, &str)> = answers.iter().map(|(s, b)| (*s, b.as_str())).collect();
        let (sent, found) = asked(moving(), &answers);
        let found = found.map(|found| found.commit().to_owned());
        (sent.len(), found.map_err(|error| error.reason()))
    }

    #[test]
    fn a_branch_at_the_commit_named_is_moved_from_it_alone() {
        let mut flow = moving();
        let mut answers = [at(FROM), MOVED.to_owned()]
            .into_iter()
            .map(|body| response(200, &[], body));
        let ran = exchange::driven(&mut flow, &mut answers);
        assert_eq!(ran.sent.len(), 2, "the branch is read, then moved");
        let (read, moved) = (&ran.sent[0], &ran.sent[1]);
        assert_eq!(read.url.expose().as_str(), "https://api.github.com/graphql");
        let (_, body) = shown(read);
        assert_eq!(body["variables"]["ref"], "refs/heads/state");
        let (_, body) = shown(moved);
        let update = &body["variables"]["input"]["refUpdates"][0];
        assert_eq!(body["variables"]["input"]["repositoryId"], "R_1");
        assert_eq!(update["beforeOid"], FROM);
        assert_eq!(update["afterOid"], TO);
        assert_eq!(update["force"], true);
        let found = ran.came.and_then(Result::ok);
        let found = found.map(|found| found.commit().to_owned());
        assert_eq!(found, Some(TO.to_owned()));
    }

    #[test]
    fn a_branch_elsewhere_is_left_where_it_is() {
        assert_eq!(ran(&[(200, at(ELSE))]), (1, Err(Kind::Conflict)));
        let gone = r#"{"data": {"repository": {"id": "R_1", "ref": null}}}"#;
        assert_eq!(ran(&[(200, gone.to_owned())]), (1, Err(Kind::Missing)));
        let none = r#"{"data": {"repository": null}}"#;
        assert_eq!(ran(&[(200, none.to_owned())]), (1, Err(Kind::Missing)));
    }

    #[test]
    fn a_move_not_said_to_be_made_is_settled_by_where_the_branch_is() {
        let moved_on = [(200, at(FROM)), (200, FAILED.to_owned()), (200, at(ELSE))];
        assert_eq!(ran(&moved_on), (3, Err(Kind::Conflict)));
        let made = [(200, at(FROM)), (502, "{}".to_owned()), (200, at(TO))];
        assert_eq!(ran(&made), (3, Ok(TO.to_owned())));
        let stood = [(200, at(FROM)), (502, "{}".to_owned()), (200, at(FROM))];
        let (sent, stood) = ran(&stood);
        assert_eq!(sent, 3);
        assert_ne!(stood, Ok(TO.to_owned()));
    }

    #[test]
    fn what_cannot_be_moved_is_refused_before_it_is_sent() {
        let github = Api::github().repository("a/b").unwrap();
        for (name, from, to) in [
            ("..", FROM, TO),
            ("state", "abc", TO),
            ("state", FROM, "abc"),
        ] {
            let refused = github.move_branch_from(name, from, to).unwrap_err();
            assert_eq!(refused.reason(), Kind::BadName);
        }
        for api in [Api::gitlab(), Api::codeberg()] {
            let repository = api.repository("a/b").unwrap();
            let refused = repository.move_branch_from("state", FROM, TO).unwrap_err();
            assert_eq!(refused.reason(), Kind::Unsupported);
        }
    }
}
