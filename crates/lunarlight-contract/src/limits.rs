//! How much of a document a contract is read from, and how much its types
//! may take on.

use lunarlight_schema::Limits as Model;

/// The most a document is read with, and the most the types of a contract
/// take on. Each bound refuses what passes it, so a document somebody else
/// wrote costs what the caller allowed and no more.
///
/// [`Default`] gives the bounds in the constants beside it. A caller whose
/// document passes one raises that one:
///
/// ```
/// use lunarlight_contract::{Contract, Kind, Limits};
///
/// let document = r#"{"openapi": "3.1.0", "paths": {}}"#;
/// let small = Limits::new().bytes(16);
/// let refused = Contract::read_any_within(document, small).unwrap_err();
/// assert_eq!(refused.reason(), Kind::TooLarge);
///
/// let wide = Limits::new().bytes(4 * 1024 * 1024).schemas(50_000);
/// assert!(Contract::read_any_within(document, wide).is_ok());
/// ```
///
/// The types together may be as long as the document may, and a caller who
/// asks for longer ones says so by [`types`](Self::types): a short document
/// that names one schema many times gives a contract as many types of it.
///
/// Two bounds stay whatever is asked: a document is at most 128 levels deep,
/// and the schema of one type at most a mebibyte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    operations: usize,
    webhooks: usize,
    skipped: usize,
    pointed: usize,
    reached: usize,
    /// The most bytes of the types, where it is not the document's.
    types: Option<usize>,
    schemas: usize,
    work: u64,
}

impl Limits {
    /// The most bytes of a document: a mebibyte, as `json` reads.
    pub const BYTES: usize = 1024 * 1024;
    /// The most operations of another writer's document: a contract holds each
    /// name to every other as it takes one, so they cost their square.
    pub const OPERATIONS: usize = 1_024;
    /// The most webhooks of another writer's document, whose names cost their
    /// square too.
    pub const WEBHOOKS: usize = 1_024;
    /// The most parts of another writer's document listed as ones a contract
    /// does not hold.
    pub const SKIPPED: usize = 32_768;
    /// The most bytes the pointers of those parts are, all of them: many parts
    /// under one long key each hold that key.
    pub const POINTED: usize = 16 * 1024 * 1024;
    /// The most bytes the components that references name are, each counted
    /// every time it is named: what names a component reads it, and may keep
    /// what it says, so a document of a megabyte whose every operation names
    /// one long component would cost a gigabyte.
    ///
    /// The types read again once one is left out, whose schema does not read,
    /// are counted with them, each time they are.
    pub const REACHED: usize = 32 * 1024 * 1024;
    /// The most schemas, `true` and `false` among them, in all the types
    /// together, as `schema` reads them: each property is one.
    pub const SCHEMAS: usize = Model::SCHEMAS;
    /// The most work reading the types does, as `schema` counts it.
    pub const WORK: u64 = Model::WORK;

    /// The default limits.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: Self::BYTES,
            operations: Self::OPERATIONS,
            webhooks: Self::WEBHOOKS,
            skipped: Self::SKIPPED,
            pointed: Self::POINTED,
            reached: Self::REACHED,
            types: None,
            schemas: Self::SCHEMAS,
            work: Self::WORK,
        }
    }

    /// The same limits, reading a document of at most `bytes` bytes.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `operations` operations of another
    /// writer's document.
    #[must_use]
    pub const fn operations(mut self, operations: usize) -> Self {
        self.operations = operations;
        self
    }

    /// The same limits, reading at most `webhooks` webhooks of another
    /// writer's document.
    #[must_use]
    pub const fn webhooks(mut self, webhooks: usize) -> Self {
        self.webhooks = webhooks;
        self
    }

    /// The same limits, listing at most `skipped` parts a contract does not
    /// hold.
    #[must_use]
    pub const fn skipped(mut self, skipped: usize) -> Self {
        self.skipped = skipped;
        self
    }

    /// The same limits, the pointers of the parts listed at most `pointed`
    /// bytes, all of them.
    #[must_use]
    pub const fn pointed(mut self, pointed: usize) -> Self {
        self.pointed = pointed;
        self
    }

    /// The same limits, the components that references name at most `reached`
    /// bytes, each counted every time it is named.
    #[must_use]
    pub const fn reached(mut self, reached: usize) -> Self {
        self.reached = reached;
        self
    }

    /// The same limits, with types of at most `types` bytes together, their
    /// names among them, in place of as many as the document may be.
    #[must_use]
    pub const fn types(mut self, types: usize) -> Self {
        self.types = Some(types);
        self
    }

    /// The same limits, reading at most `schemas` schemas in all the types
    /// together.
    #[must_use]
    pub const fn schemas(mut self, schemas: usize) -> Self {
        self.schemas = schemas;
        self
    }

    /// The same limits, doing at most `work` work as the types are read.
    #[must_use]
    pub const fn work(mut self, work: u64) -> Self {
        self.work = work;
        self
    }

    /// The most bytes of a document.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most operations of another writer's document.
    #[must_use]
    pub const fn most_operations(self) -> usize {
        self.operations
    }

    /// The most webhooks of another writer's document.
    #[must_use]
    pub const fn most_webhooks(self) -> usize {
        self.webhooks
    }

    /// The most parts listed that a contract does not hold.
    #[must_use]
    pub const fn most_skipped(self) -> usize {
        self.skipped
    }

    /// The most bytes the pointers of the parts listed are.
    #[must_use]
    pub const fn most_pointed(self) -> usize {
        self.pointed
    }

    /// The most bytes the components that references name are.
    #[must_use]
    pub const fn most_reached(self) -> usize {
        self.reached
    }

    /// The most bytes of the types together, their names among them: as many
    /// as the document may be, unless [`types`](Self::types) says otherwise.
    #[must_use]
    pub const fn most_types(self) -> usize {
        match self.types {
            Some(types) => types,
            None => self.bytes,
        }
    }

    /// The most schemas in all the types together.
    #[must_use]
    pub const fn most_schemas(self) -> usize {
        self.schemas
    }

    /// The most work reading the types does.
    #[must_use]
    pub const fn most_work(self) -> u64 {
        self.work
    }

    /// What the model of the types is read within, from the `written` bytes
    /// they are as one document.
    ///
    /// That is how long they are and bounds nothing: a contract takes no more
    /// than [`most_types`](Self::most_types) bytes of them, asked before one
    /// is read or the document written, and what the document has beside them
    /// is a few bytes for each.
    pub(crate) const fn model(self, written: usize) -> Model {
        Model::new()
            .bytes(written)
            .schemas(self.schemas)
            .work(self.work)
    }
}

/// [`Limits::new`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bound_is_set_alone_and_read_back() {
        let limits = Limits::new()
            .bytes(1)
            .operations(2)
            .webhooks(3)
            .skipped(4)
            .pointed(5)
            .reached(6)
            .schemas(7)
            .work(8);
        assert_eq!(limits.most_bytes(), 1);
        assert_eq!(limits.most_operations(), 2);
        assert_eq!(limits.most_webhooks(), 3);
        assert_eq!(limits.most_skipped(), 4);
        assert_eq!(limits.most_pointed(), 5);
        assert_eq!(limits.most_reached(), 6);
        assert_eq!(limits.most_schemas(), 7);
        assert_eq!(limits.most_work(), 8);
        assert_eq!(limits.model(9), Model::new().bytes(9).schemas(7).work(8));
        // As long as the document, until the caller says otherwise.
        assert_eq!(limits.most_types(), 1);
        assert_eq!(limits.types(10).most_types(), 10);
        assert_eq!(limits.types(10).most_bytes(), 1);
        assert_eq!(Limits::new().most_types(), Limits::BYTES);
        assert_eq!(Limits::default(), Limits::new());
    }
}
