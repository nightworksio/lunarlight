// What crosses between a Worker and an object while each runs another version of the crate: the
// messages of commit c4559d4ba, as it wrote them. A message here is never changed, since a side that
// writes it may still be running. A change to what crosses adds its own beside them.

/** What a Worker of c4559d4ba asks: a table, a row of each kind of value, and the row read back. */
const ASKED = [
  { sql: "CREATE TABLE crossed (id INTEGER, words TEXT, bytes BLOB, none TEXT)", params: [], answers: "changes" },
  {
    sql: "INSERT INTO crossed VALUES (?1, ?2, ?3, ?4)",
    params: [7, "seven", new Uint8Array([0, 255]), null],
    answers: "changes",
  },
  { sql: "SELECT id, words, bytes, none FROM crossed", params: [], answers: "rows" },
];

/** What an object of c4559d4ba answers it with, which names no column. */
const ANSWERED = {
  answers: [
    { rows: [], changed: 0 },
    { rows: [], changed: 1 },
    { rows: [[7, "seven", new Uint8Array([0, 255]), null]], changed: 0 },
  ],
};

/** A statement whose column no object reads. */
const FRACTION = [{ sql: "SELECT 0.5 AS half", params: [], answers: "rows" }];

/** What an object of c4559d4ba answers that with. */
const FAILED = {
  failed: "refused",
  reason: "statement 1: a column holds a fraction; cast it to text in the statement",
  said: {
    message: "a column holds a fraction; cast it to text in the statement",
    column: { index: 0, name: "half", held: "fraction", type: undefined },
  },
};

/** Whether `one` holds all that `kept` does: a side reads each member by its name, and passes over others. */
const holds = (one, kept) => {
  if (kept instanceof Uint8Array) return one instanceof Uint8Array && String(one) === String(kept);
  if (Array.isArray(kept)) {
    return Array.isArray(one) && one.length === kept.length && kept.every((each, at) => holds(one[at], each));
  }
  if (typeof kept !== "object" || kept === null) return one === kept;
  return typeof one === "object" && one !== null && Object.keys(kept).every((name) => holds(one[name], kept[name]));
};

/** A namespace whose object is asked `asked` and answers `answered`. */
const answering = (asked, answered) => ({
  idFromName: (name) => name,
  get: () => ({
    transaction: (one) =>
      holds(one, asked) ? answered : { failed: "refused", reason: "the object was asked what c4559d4ba does not read" },
  }),
});

/** What the object of `kept` does wrong for a Worker of another version, a text for each. */
const asked = async (kept) => {
  const object = kept.get(kept.idFromName("crossed"));
  const wrong = [];
  const check = (right, what) => right || wrong.push(what);
  check(holds(await object.transaction(ASKED), ANSWERED), "an older Worker does not read the object's answers");
  const { reason, said, ...failed } = await object.transaction(FRACTION);
  const { message, column } = said ?? {};
  check(
    failed.failed === FAILED.failed && [reason, message].every((text) => typeof text === "string"),
    "an older Worker does not read why the object failed",
  );
  check(holds(column, FAILED.said.column), "an older Worker does not read which column was not read");
  // A later Worker's word is refused before any statement runs, and its member is passed over.
  const [, , select] = ASKED;
  const worded = [
    { sql: "DELETE FROM crossed", params: [], answers: "changes" },
    { ...select, answers: "a later word" },
  ];
  check((await object.transaction(worded)).failed === "refused", "the object took a word it does not know");
  const { answers } = await object.transaction([{ ...select, later: true }]);
  check(holds(answers, ANSWERED.answers.slice(2)), "the object did not pass over a member it does not know");
  return wrong;
};

/**
 * What fails where the two sides run two versions: the object of `kept` asked by a Worker of another,
 * and `reads`, the crate's own Worker, answered by an object of another.
 */
export const crossed = async (kept, reads, conforms) => {
  const later = {
    failed: "a later side",
    reason: "it moved",
    said: { message: "it moved", column: { index: 0, name: "half", held: "a later kind", type: undefined } },
    later: true,
  };
  const [created, inserted, selected] = ANSWERED.answers;
  const named = (names) => answering(ASKED, { answers: [created, inserted, { ...selected, names }] });
  const read = await reads(
    answering(ASKED, ANSWERED),
    answering(FRACTION, FAILED),
    answering(FRACTION, later),
    [null, "id", [7], {}].map(named),
  );
  const wrong = await asked(kept);
  return read === conforms && wrong.length === 0 ? conforms : [...wrong, read].join("\n");
};
