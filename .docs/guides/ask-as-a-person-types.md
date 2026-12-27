# Asking as a person types

A field searches while somebody types in it, or says whether a name is free.
Two values do that together, one for the person and one for the network:

| Value | Component | What it decides |
|---|---|---|
| `Asking` | [`parts`](../components/page.md#parts) | when to ask, what is shown meanwhile, and what is read aloud |
| `Newest` | [`client`](../components/apps.md#client) | which request is under way, and that one before it is given up |

`Asking` sends nothing. Each thing that happens to the field is told to it,
and what it answers, a `Does`, is carried out:

<!-- from: crates/lunarlight/tests/page.rs -->

```rust
/// Carries out what the field `does`, and has `say` read a state aloud.
async fn carry_out<H: Http>(
    &self,
    client: &Client<H>,
    does: Does,
    say: impl Fn(State),
) -> Result<(), ClientError> {
    if does.drops.is_some() {
        self.newest.forget();
    }
    if let Some(state) = does.says {
        say(state);
    }
    let Some((number, text)) = does.asks else {
        return Ok(());
    };
    let ask = Ask::get("/api/notes").query("q", &text);
    let asked = self.newest.ask(client.ask(ask.reads::<Vec<String>>()));
    // Nothing comes back of a question that was given up.
    let Some(found) = asked.await else {
        return Ok(());
    };
    let (does, came) = match found {
        Ok(notes) => (self.asking.borrow_mut().answered(number, notes), Ok(())),
        Err(why) => (self.asking.borrow_mut().failed(number), Err(why)),
    };
    if let Some(state) = does.says {
        say(state);
    }
    came
}
```

- **`drops` comes first.** The person typed on, so the request under way is
  given up at that key. Without `forget` it would run until the pause is over
  and the next is sent.
- **A question given up comes back as nothing**, and `Asking` is told nothing
  of it. It passes an answer to an older question over as well, so no order
  in which answers come shows the wrong one.
- **A failure is told to `Asking`, and handed on.** The field keeps its last
  good answer. The page looks at the failure's `reason()`: where the session
  ended, it has [the person sign in](keep-unsaved-text.md).

## What is told to it

| What happens | What is called |
|---|---|
| the field changes | `typed`, with the text |
| the moment `due_ms` names comes | `tick` |
| the person asks again after a failure | `again` |
| the field is emptied, or its form closed | `clear` |

Each answers a `Does`. Take it into a variable before it is carried out, so
that the `RefCell` it came from is free again while the request is out:

<!-- from: crates/lunarlight/tests/page.rs -->

```rust
let does = search.asking.borrow_mut().tick(700);
let last = answered(search.carry_out(&client, does, say)).unwrap();
```

In an application of Leptos, `use_asking` calls `typed` and `tick`, and waits
between them. In a browser with no framework a `Timer` of `lunarlight-dom`
waits until `due_ms`.

## What the person sees and hears

- `state()` is what the field shows: that it waits, checks, is checked or
  failed. `good()` is the last answer and the text it is about. Show it while
  a newer one is asked for, so that the list does not blink.
- `says` is a state to read aloud, by the page's own words in a region that
  `Notices` writes. A person who types on hears once that it is being checked,
  and not at each key.

## In TypeScript

`Asking` is in `@nightworksio/lunarlight-parts` and answers the same. An
`AbortController` for each question takes the place of `Newest`: `drops` is
where it is aborted.
