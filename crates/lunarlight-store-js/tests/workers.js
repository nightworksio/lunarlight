// D1 and a Durable Object's storage as a Worker's code is handed them, made of Node's own SQLite,
// so their crates' suites run in Node as they do inside workerd. Each answers, and throws, in the
// shapes and the words of the binding it stands in for, as far as the crates read them: a row of D1
// as an object, of an object's storage as a list, and an error as SQLite's message followed by the
// name of its code. The file is one expression, which `eval` answers.
(() => {
  const { DatabaseSync } = process.getBuiltinModule("node:sqlite");

  // SQLite's primary codes, by number.
  const PRIMARY = [
    "OK",
    "ERROR",
    "INTERNAL",
    "PERM",
    "ABORT",
    "BUSY",
    "LOCKED",
    "NOMEM",
    "READONLY",
    "INTERRUPT",
    "IOERR",
    "CORRUPT",
    "NOTFOUND",
    "FULL",
    "CANTOPEN",
    "PROTOCOL",
    "EMPTY",
    "SCHEMA",
    "TOOBIG",
    "CONSTRAINT",
    "MISMATCH",
    "MISUSE",
    "NOLFS",
    "AUTH",
    "FORMAT",
    "RANGE",
    "NOTADB",
    "NOTICE",
    "WARNING",
  ];

  // The extended codes of a constraint, each the primary code with its own number above it.
  const CONSTRAINTS = [
    "",
    "CHECK",
    "COMMITHOOK",
    "FOREIGNKEY",
    "FUNCTION",
    "NOTNULL",
    "PRIMARYKEY",
    "TRIGGER",
    "UNIQUE",
    "VTAB",
    "ROWID",
    "PINNED",
    "DATATYPE",
  ];

  // What the binding refuses before SQLite is asked, in its own words.
  const UNBOUND = "Wrong number of parameter bindings for SQL query.";

  // `thrown`, an error of Node's SQLite, as the binding words it: SQLite's message, the name of its
  // code, and the more exact name after that where it has one. What is no error of SQLite's is
  // thrown as it was.
  const worded = (thrown, prefix) => {
    const code = thrown?.errcode;
    if (typeof code !== "number") return thrown;
    const primary = PRIMARY[code & 0xff] ?? "ERROR";
    const exact = primary === "CONSTRAINT" ? CONSTRAINTS[code >> 8] : undefined;
    const extended = exact ? ` (extended: SQLITE_CONSTRAINT_${exact})` : "";
    return new Error(`${prefix}${thrown.message}: SQLITE_${primary}${extended}`);
  };

  // How many values `sql` takes, as SQLite counts them: the highest number of a parameter, where a
  // `?` alone is the one after the highest before it and a name the one after that where it is new.
  // Nothing in a string, a quoted name or a comment is a parameter.
  const parameters = (sql) => {
    let most = 0;
    const named = new Set();
    let at = 0;
    const word = /[A-Za-z0-9_$]/;
    while (at < sql.length) {
      const one = sql[at];
      const closing = { "'": "'", '"': '"', "`": "`", "[": "]" }[one];
      if (closing) {
        let end = sql.indexOf(closing, at + 1);
        // A quote that is doubled is one quote inside.
        while (end !== -1 && closing !== "]" && sql[end + 1] === closing) end = sql.indexOf(closing, end + 2);
        at = end === -1 ? sql.length : end + 1;
      } else if (sql.startsWith("--", at)) {
        const end = sql.indexOf("\n", at);
        at = end === -1 ? sql.length : end + 1;
      } else if (sql.startsWith("/*", at)) {
        const end = sql.indexOf("*/", at + 2);
        at = end === -1 ? sql.length : end + 2;
      } else if (one === "?") {
        const digits = /^\d+/.exec(sql.slice(at + 1))?.[0] ?? "";
        most = digits ? Math.max(most, Number(digits)) : most + 1;
        at += 1 + digits.length;
      } else if (":@$".includes(one) && word.test(sql[at + 1] ?? "") && !word.test(sql[at - 1] ?? "")) {
        let end = at + 1;
        while (end < sql.length && word.test(sql[end])) end += 1;
        const name = sql.slice(at, end);
        if (!named.has(name)) {
          named.add(name);
          most += 1;
        }
        at = end;
      } else {
        at += 1;
      }
    }
    return most;
  };

  // A database in memory that keeps its foreign keys, as both bindings do.
  const opened = () => {
    const database = new DatabaseSync(":memory:");
    database.exec("PRAGMA foreign_keys = ON");
    return database;
  };

  // Runs `run` in a transaction of `database` that is kept where it ends well and rolled back where
  // it throws, or where SQLite refuses to keep it, as a key that was put off to its end is wrong.
  const transacted = (database, run, prefix) => {
    database.exec("SAVEPOINT binding");
    const back = () => database.exec("ROLLBACK TO binding; RELEASE binding");
    let answered;
    try {
      answered = run();
    } catch (thrown) {
      back();
      throw thrown;
    }
    try {
      database.exec("RELEASE binding");
    } catch (thrown) {
      back();
      throw worded(thrown, prefix);
    }
    return answered;
  };

  // `sql` prepared on `database`, held to the count of values it takes.
  const prepared = (database, sql, values, prefix) => {
    let statement;
    try {
      statement = database.prepare(sql);
    } catch (thrown) {
      throw worded(thrown, prefix);
    }
    if (parameters(sql) !== values.length) throw new Error(`${prefix}${UNBOUND}`);
    return statement;
  };

  // What `run` answers, where an error of SQLite's is worded as the binding words it.
  const asked = (run, prefix) => {
    try {
      return run();
    } catch (thrown) {
      throw worded(thrown, prefix);
    }
  };

  // How many rows were changed since `database` was opened, by statements, triggers and keys alike.
  const total = (database) => database.prepare("SELECT total_changes() AS total").get().total;

  // A D1 database, and a session of it, which tells how far it has read.
  const d1 = () => {
    const database = opened();
    const prefix = "D1_ERROR: ";
    // What D1 answers of one statement: its rows, each an object of its columns, and whether it
    // changed a row, be it by a trigger or a key.
    const ran = ({ sql, values }) => {
      const statement = prepared(database, sql, values, prefix);
      const before = total(database);
      const results = asked(() => statement.all(...values), prefix);
      const changes = total(database) - before;
      return { results, success: true, meta: { changes, changed_db: changes > 0 } };
    };
    const binding = {
      prepare: (sql) => ({ bind: (...values) => ({ sql, values }) }),
      // A batch runs whole or not at all, and is answered later, as D1 answers over the network.
      batch: async (statements) => {
        await null;
        if (statements.length === 0) throw new Error(`${prefix}No SQL statements detected.`);
        return transacted(database, () => statements.map(ran), prefix);
      },
      withSession: () => ({ ...binding, getBookmark: () => null }),
    };
    return binding;
  };

  // The storage of a Durable Object whose class keeps its state in SQLite.
  const storage = () => {
    const database = opened();
    const sql = {
      exec: (query, ...values) => {
        const statement = prepared(database, query, values, "");
        const columnNames = statement.columns().map((column) => column.name);
        statement.setReturnArrays(true);
        const rows = asked(() => statement.all(...values), "");
        return { columnNames, raw: () => ({ toArray: () => rows }) };
      },
    };
    return {
      get sql() {
        return sql;
      },
      transactionSync: (run) => transacted(database, run, ""),
    };
  };

  // A namespace of Durable Objects, an object to each name, whose stub's `transaction` hands what
  // it was asked to `answer` with the object's storage, as the object's class does. What crosses is
  // copied each way, as workerd copies what a call sends and returns. A stub calls any method, and
  // one its class lacks throws.
  const namespace = (answer) => {
    const objects = new Map();
    const of = (name) => {
      if (!objects.has(name)) objects.set(name, storage());
      return objects.get(name);
    };
    const stub = (name) =>
      new Proxy(
        {},
        {
          get: (_, method) => {
            if (typeof method !== "string" || method === "then") return undefined;
            return async (asked) => {
              await null;
              if (method !== "transaction") {
                throw new TypeError(`The RPC receiver does not implement the method "${method}".`);
              }
              return structuredClone(answer(of(name), structuredClone(asked)));
            };
          },
        },
      );
    return { idFromName: (name) => ({ name }), get: (id) => stub(id.name) };
  };

  return { d1, storage, namespace, parameters };
})();
