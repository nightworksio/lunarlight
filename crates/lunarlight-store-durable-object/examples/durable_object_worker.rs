//! The suites of every SQL database and of a key-value store kept in a
//! table of one, as a module for a Worker, which `workerd.rs` runs inside
//! workerd, and `node.rs` in Node over a fake of the storage: in the
//! object, and from the Worker through a stub of it. And
//! what the Worker reads of an object of another version.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub(crate) mod worker {
    use lunarlight_store::{
        Answer, Column, FailedKind, Said, Sql, Statement, StoreError, Unreadable, Value,
    };
    use lunarlight_store_durable_object::{DurableObjectSql, ReachedSql};
    use lunarlight_testkit::conformance::{sql_conformance, sql_kv_conformance};
    use lunarlight_testkit::hosted::{CONFORMS, kind_alone, said};
    use wasm_bindgen::prelude::*;

    /// Runs the suites over `storage`, in the object, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(storage: JsValue) -> String {
        suites(&DurableObjectSql::new(storage), "DurableObjectSql").await
    }

    /// Runs the suites over the object `reached` of `namespace`, from the
    /// Worker, and answers what failed; and that a stub calling a method
    /// the object's class lacks is answered by none.
    #[wasm_bindgen]
    pub async fn reached(namespace: JsValue) -> String {
        let elsewhere = ReachedSql::new(namespace.clone(), "reached").calling("elsewhere");
        let select = vec![Statement::query("SELECT 1", Vec::new())];
        let called = match elsewhere.transaction(select).await {
            Ok(_) => Err("a stub calling a method its class lacks was answered".to_owned()),
            Err(_) => Ok(()),
        };
        let ran = suites(&ReachedSql::new(namespace, "reached"), "ReachedSql").await;
        said(
            [called]
                .into_iter()
                .chain((ran != CONFORMS).then_some(Err(ran))),
        )
    }

    /// What a suite that passed says, for the script that words the rest.
    #[wasm_bindgen]
    #[must_use]
    pub fn conforms() -> String {
        CONFORMS.to_owned()
    }

    /// Asks objects of other versions, each behind a namespace of its own,
    /// and answers what the Worker does not read as it should: `older`
    /// answers rows without names, `failing` says of a column that it holds
    /// a fraction, `later` fails in words of a later version, and each of
    /// `misnamed` gives as names what is no list of texts.
    #[wasm_bindgen]
    pub async fn reads(
        older: JsValue,
        failing: JsValue,
        later: JsValue,
        misnamed: js_sys::Array,
    ) -> String {
        let fraction = "a column holds a fraction; cast it to text in the statement";
        let half = Column {
            index: 0,
            name: "half".to_owned(),
            held: Unreadable::Fraction,
        };
        let kept = vec![
            Answer::changed(0),
            Answer::changed(1),
            Answer::rows(vec![row()]),
        ];
        let refused = StoreError::refused(format_args!("statement 1: {fraction}"))
            .with_said(Said::new(fraction).with_column(half));
        // A side and a kind this Worker does not know: the store may answer
        // once both are of one version, and the column is not told.
        let moved = StoreError::unavailable("it moved").with_said(Said::new("it moved"));
        let mut ran = vec![
            same(
                "an older object's answers",
                &answered(older).await,
                &Ok(kept),
            ),
            same(
                "an older object's error",
                &halved(failing).await,
                &Err(refused),
            ),
            same("a later object's error", &halved(later).await, &Err(moved)),
        ];
        for namespace in misnamed {
            let failed = answered(namespace).await.map_err(|error| error.failed());
            let what = "names that are no list of texts";
            ran.push(same(what, &failed, &Err(FailedKind::Unavailable)));
        }
        said(ran)
    }

    /// Whether `read` of `what` is what was `meant`.
    fn same<T: PartialEq + std::fmt::Debug>(what: &str, read: &T, meant: &T) -> Result<(), String> {
        if read == meant {
            Ok(())
        } else {
            Err(format!("{what} read as {read:?}, and not {meant:?}"))
        }
    }

    /// A row of each kind of value.
    fn row() -> Vec<Value> {
        vec![
            Value::Integer(7),
            Value::Text("seven".to_owned()),
            Value::Bytes(vec![0, 255]),
            Value::Null,
        ]
    }

    /// What the object of `namespace` answers the statements `crossed.mjs`
    /// keeps, asked by the Worker.
    async fn answered(namespace: JsValue) -> Result<Vec<Answer>, StoreError> {
        let made = "CREATE TABLE crossed (id INTEGER, words TEXT, bytes BLOB, none TEXT)";
        let statements = vec![
            Statement::change(made, Vec::new()),
            Statement::change("INSERT INTO crossed VALUES (?1, ?2, ?3, ?4)", row()),
            Statement::query("SELECT id, words, bytes, none FROM crossed", Vec::new()),
        ];
        ReachedSql::new(namespace, "crossed")
            .transaction(statements)
            .await
    }

    /// What the object of `namespace` answers a query for a fraction.
    async fn halved(namespace: JsValue) -> Result<Vec<Answer>, StoreError> {
        let select = vec![Statement::query("SELECT 0.5 AS half", Vec::new())];
        ReachedSql::new(namespace, "crossed")
            .transaction(select)
            .await
    }

    /// What the object answers a Worker's transaction with.
    #[wasm_bindgen]
    pub fn answer(storage: JsValue, asked: &JsValue) -> JsValue {
        DurableObjectSql::new(storage).answer(asked)
    }

    /// Runs the suites over `sql`, and answers what failed, and whether it
    /// shows more of itself than `kind`.
    async fn suites(sql: &(impl Sql + std::fmt::Debug), kind: &str) -> String {
        let showing = kind_alone(sql, kind);
        said([
            sql_conformance()
                .run(sql)
                .await
                .map_err(|failed| failed.to_string()),
            sql_kv_conformance()
                .run(sql)
                .await
                .map_err(|failed| failed.to_string()),
            showing,
        ])
    }
}
