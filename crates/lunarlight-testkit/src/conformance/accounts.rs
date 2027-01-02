//! What every application's accounts do.

use lunarlight_secret::Secret;
use lunarlight_signin::{Account, Accounts, NewHash};

use super::{Failure, ensure, together};

crate::suite! {
    /// What every [`Accounts`] does: it makes one account to an address, hands
    /// an account back as it was made, and keeps a password only in place of
    /// the one that was judged. Of two writers that judged one password, the
    /// first wins and the second is told that it did not, or a password
    /// judged before a reset is written over the one the reset kept.
    ///
    /// An application runs its own through it, over the database it keeps
    /// them in. The port takes no account away, so neither does a run: hand
    /// it accounts of the test's own. Each case makes its accounts at
    /// addresses of `lunarlight.example` that no account has, and so passes
    /// over what an earlier run left.
    ///
    /// The port makes no account without a password, so an application that
    /// has such accounts holds one to [`first_password`] as well.
    pub fn accounts_conformance<A: Accounts>:
        an_account_is_found_by_its_address_and_by_its_subject,
        the_longest_hash_is_handed_back_as_it_was_kept,
        an_address_has_one_account,
        of_requests_for_one_address_at_once_one_makes_the_account,
        a_password_is_kept_only_in_place_of_the_one_that_was_judged,
        of_writers_that_judged_one_password_one_wins,
        a_password_is_not_kept_over_one_where_none_was_judged,
        a_password_is_kept_for_its_own_account_alone,
        an_address_is_verified_for_its_own_account_alone,
}

/// The hashes of those that write at once.
const RACERS: [&str; 4] = ["first", "second", "third", "fourth"];

/// How many bytes the longest hash an [`Accounts`] is handed has.
const MOST_HASH_BYTES: usize = 256;

/// How many addresses a case tries for one that no account has.
const MOST_TRIES: u32 = 1_000;

fn hash(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

/// An address of the case `name` that no account has.
async fn free<A: Accounts>(accounts: &A, name: &str) -> Result<String, Failure> {
    for tried in 1..=MOST_TRIES {
        let address = format!("conformance-{name}-{tried}@lunarlight.example");
        if accounts.find(&address).await?.is_none() {
            return Ok(address);
        }
    }
    Err(Failure::new(
        "an account was found by every address that was tried",
    ))
}

/// An account of the case `name`, made with the password whose hash is `text`.
async fn made<A: Accounts>(accounts: &A, name: &str, text: &str) -> Result<Account, Failure> {
    let (address, hash) = (free(accounts, name).await?, hash(text));
    let subject = accounts.add(&address, &hash).await?;
    let subject = subject.ok_or_else(|| Failure::new("no account was made at a free address"))?;
    Ok(Account::new(subject, address).password(hash))
}

/// Fails the case with `otherwise` unless the account is as `expected`.
async fn is_still<A: Accounts>(
    accounts: &A,
    expected: &Account,
    otherwise: &str,
) -> Result<(), Failure> {
    let found = accounts.of(expected.subject()).await?;
    ensure(found.as_ref() == Some(expected), otherwise)
}

/// Whether the password `text` was kept in place of the one `judged` has.
async fn kept<A: Accounts>(accounts: &A, judged: &Account, text: &str) -> Result<bool, Failure> {
    let hash = hash(text);
    let new = NewHash::over(judged, &hash);
    Ok(accounts.keep(judged.subject(), new).await?)
}

/// Fails unless of two that judged the password `judged` has, one after the
/// other, the first keeps its own and the second is told that it did not.
async fn the_first_wins<A: Accounts>(accounts: &A, judged: &Account) -> Result<(), Failure> {
    ensure(
        kept(accounts, judged, "first").await?,
        "a password was not kept in place of the one that was judged",
    )?;
    ensure(
        !kept(accounts, judged, "second").await?,
        "a password was said to be kept in place of one the account had no longer",
    )?;
    is_still(
        accounts,
        &judged.clone().password(hash("first")),
        "the account has another password than the first that was kept",
    )
    .await
}

/// Whether the account of `subject`, which has no password, is given one once:
/// of two that found it without, the first keeps its password and the second
/// is told that it did not.
///
/// An [`Accounts`] over SQL that compares the hashes with `=` never keeps a
/// first password, as nothing equals `NULL`, and nobody is told why: whoever
/// signs in at a provider can then never choose a password. The port makes no
/// such account, so the test makes it as the application does, and names it
/// here.
///
/// # Errors
///
/// Why it is not, or that there is no account of `subject` without a password.
pub async fn first_password<A: Accounts>(accounts: &A, subject: &str) -> Result<(), Failure> {
    let found = accounts.of(subject).await?;
    let without = found.filter(|account| !account.has_password());
    let without =
        without.ok_or_else(|| Failure::new("no account of that subject has no password"))?;
    the_first_wins(accounts, &without).await
}

async fn an_account_is_found_by_its_address_and_by_its_subject<A: Accounts>(
    accounts: &A,
) -> Result<(), Failure> {
    let account = made(accounts, "found", "one").await?;
    let found = accounts.find(account.address()).await?;
    ensure(
        found.as_ref() == Some(&account),
        "by its address it is not found as it was made",
    )?;
    is_still(
        accounts,
        &account,
        "by its subject it is not found as it was made",
    )
    .await
}

async fn the_longest_hash_is_handed_back_as_it_was_kept<A: Accounts>(
    accounts: &A,
) -> Result<(), Failure> {
    let (added, new) = ("$".repeat(MOST_HASH_BYTES), "=".repeat(MOST_HASH_BYTES));
    let account = made(accounts, "longest", &added).await?;
    is_still(accounts, &account, "the hash it was made with is another").await?;
    ensure(
        kept(accounts, &account, &new).await?,
        "a hash was not kept in place of the longest",
    )?;
    let expected = account.password(hash(&new));
    is_still(accounts, &expected, "the hash that was kept is another").await
}

async fn an_address_has_one_account<A: Accounts>(accounts: &A) -> Result<(), Failure> {
    let account = made(accounts, "taken", "one").await?;
    let again = accounts.add(account.address(), &hash("two")).await?;
    ensure(again.is_none(), "a second account was made at its address")?;
    is_still(
        accounts,
        &account,
        "the account was changed by a second at its address",
    )
    .await
}

async fn of_requests_for_one_address_at_once_one_makes_the_account<A: Accounts>(
    accounts: &A,
) -> Result<(), Failure> {
    let (address, hash) = (free(accounts, "race-to-add").await?, hash("one"));
    let added = together(RACERS.map(|_| accounts.add(&address, &hash))).await;
    let added = added.into_iter().collect::<Result<Vec<_>, _>>()?;
    ensure(
        added.iter().flatten().count() == 1,
        "other than one of them made an account",
    )
}

async fn a_password_is_kept_only_in_place_of_the_one_that_was_judged<A: Accounts>(
    accounts: &A,
) -> Result<(), Failure> {
    let account = made(accounts, "judged", "old").await?;
    the_first_wins(accounts, &account).await
}

async fn of_writers_that_judged_one_password_one_wins<A: Accounts>(
    accounts: &A,
) -> Result<(), Failure> {
    let account = made(accounts, "race-to-keep", "old").await?;
    let answers = together(RACERS.map(|racer| kept(accounts, &account, racer))).await;
    let answers = answers.into_iter().collect::<Result<Vec<_>, _>>()?;
    let won = RACERS.iter().zip(answers).filter(|(_, won)| *won);
    let won: Vec<&str> = won.map(|(racer, _)| *racer).collect();
    let [winner] = won[..] else {
        return Err(Failure::new("other than one of them was told that it won"));
    };
    is_still(
        accounts,
        &account.password(hash(winner)),
        "the account has another password than the one that won",
    )
    .await
}

async fn a_password_is_not_kept_over_one_where_none_was_judged<A: Accounts>(
    accounts: &A,
) -> Result<(), Failure> {
    let account = made(accounts, "none-judged", "old").await?;
    let without = Account::new(account.subject(), account.address());
    ensure(
        !kept(accounts, &without, "new").await?,
        "a first password was said to be kept where the account had one",
    )?;
    is_still(accounts, &account, "its password was written over").await
}

async fn a_password_is_kept_for_its_own_account_alone<A: Accounts>(
    accounts: &A,
) -> Result<(), Failure> {
    let account = made(accounts, "own-password", "same").await?;
    let other = made(accounts, "other-password", "same").await?;
    ensure(
        kept(accounts, &account, "new").await?,
        "a password was not kept in place of the one that was judged",
    )?;
    is_still(
        accounts,
        &other,
        "an account whose password had the same hash was changed as well",
    )
    .await
}

async fn an_address_is_verified_for_its_own_account_alone<A: Accounts>(
    accounts: &A,
) -> Result<(), Failure> {
    let account = made(accounts, "own-address", "old").await?;
    let other = made(accounts, "other-address", "old").await?;
    accounts.verify(account.subject()).await?;
    let account = account.verified(true);
    is_still(
        accounts,
        &account,
        "it is not the account it was, with its address verified",
    )
    .await?;
    is_still(accounts, &other, "another account was changed as well").await?;
    kept(accounts, &account, "new").await?;
    is_still(
        accounts,
        &account.password(hash("new")),
        "with a new password its address is verified no more",
    )
    .await
}

#[cfg(test)]
mod tests;
