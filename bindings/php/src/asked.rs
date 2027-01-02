//! A callable of the application's, asked from inside a crate's walk that
//! cannot stop.
//!
//! The walk asks it something for each piece it comes to, and cannot be
//! told to stop: so the first thing that fails as it is asked is kept,
//! nothing more is asked, and it is thrown once the walk is done, in place
//! of what the walk made.

use std::cell::RefCell;

use ext_php_rs::convert::IntoZvalDyn;
use ext_php_rs::exception::PhpException;
use ext_php_rs::types::{ZendCallable, Zval};

use crate::{calling, failure};

/// A callable to be asked, and the first thing that failed as it was asked.
/// What failed is kept in a cell, so that a walk that takes a closure it
/// calls through a shared reference can ask it too.
pub(crate) struct Asked<'a> {
    callable: ZendCallable<'a>,
    failed: RefCell<Option<PhpException>>,
}

impl<'a> Asked<'a> {
    /// `callable`, to be asked.
    ///
    /// # Errors
    ///
    /// A `TypeError` that says `refused` where it is no callable.
    pub(crate) fn of(callable: &'a Zval, refused: &str) -> Result<Self, PhpException> {
        let callable = calling::callable(callable).map_err(|_| failure::type_error(refused))?;
        Ok(Self {
            callable,
            failed: RefCell::new(None),
        })
    }

    /// What the callable answers for `argument`, as `read` reads it, or the
    /// default once anything failed. An answer `read` reads nothing of is a
    /// `TypeError` that says `wanted`.
    pub(crate) fn ask<T: Default>(
        &self,
        argument: &dyn IntoZvalDyn,
        read: fn(&Zval) -> Option<T>,
        wanted: &str,
    ) -> T {
        if self.failed.borrow().is_some() {
            return T::default();
        }
        let answer = calling::call(&self.callable, vec![argument]);
        match answer.map(|answer| read(&answer)) {
            Ok(Some(answer)) => answer,
            Ok(None) => self.failed(failure::type_error(wanted)),
            Err(_) => self.failed(failure::thrown()),
        }
    }

    /// Keeps `failed`, where nothing failed before it, and answers the
    /// default in place of what failed.
    pub(crate) fn failed<T: Default>(&self, failed: PhpException) -> T {
        self.failed.borrow_mut().get_or_insert(failed);
        T::default()
    }

    /// `answer`, or what failed first as it was made.
    ///
    /// # Errors
    ///
    /// That.
    pub(crate) fn answered<T>(self, answer: T) -> Result<T, PhpException> {
        self.failed.into_inner().map_or(Ok(answer), Err)
    }
}
