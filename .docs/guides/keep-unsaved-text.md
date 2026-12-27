# Unsaved text and a session that ends

Somebody writes for an hour, and their session ends meanwhile. They press
Save, and are to lose nothing: not the text, and not their place in it.

## The save

A question to the API that fails says why, and a session that ended is told
from every other refusal. The text is taken for saved only where it is still
what was sent:

<!-- from: crates/lunarlight/tests/page.rs -->

```rust
/// Saves the text as it is at this moment.
async fn save<H: Http>(&self, client: &Client<H>) -> Result<(), ClientError> {
    let sent = self.text.borrow().clone();
    client.ask(Ask::put("/api/notes/7").json(&sent)?).await?;
    // A person may have typed on meanwhile, and that is not saved.
    if *self.text.borrow() == sent {
        self.leaving.borrow_mut().saved("note");
    }
    Ok(())
}
```

What the page does is by the `reason()` of the failure:

| `Kind` | What the page does |
|---|---|
| `Ended` | has the person sign in, and saves again |
| `Offline` | says so, and saves again once there is a network |
| `Refused` | shows the problem beside the text |
| any for which `may_be_done()` is true | reads what is there before it saves again |

`Ended` says that nothing was saved, so the same save is asked again as it
is. A `POST` that may have been done is asked again under the `idempotent` key
it had, where the application keeps those keys.

## Signing in on the page

Keep the page, and open the sign-in in a dialog over it. The text, the cursor
and what can be undone stay where they are. The new session has a token of its
own, which the client is given:

<!-- from: crates/lunarlight/tests/page.rs -->

```rust
let client = client.csrf(token);
assert_eq!(answered(note.save(&client)).unwrap(), Ok(()));
```

- **The old token is refused.** Hand the new one to every client the page
  has, or keep one client and hand it out.
- **Look at who signed in.** Another person may, on a computer that is shared.
  Save the text only where it is the person who wrote it, and else ask.
- **`Dialog` says where the focus goes** as the dialog closes: back to the
  text.

## Signing in on another page

Where a person signs in with a provider or by a link, the page is left. Keep
the text first, as a draft, and then go:

1. Write the text to the session's storage, with the note it is of, the
   version it was written over, and who wrote it.
2. Tell `Leaving` that it is `saved`: nothing would be lost, and the browser
   would ask about it otherwise.
3. As the page opens again, look for a draft of the same person. Put its text
   in the field, tell `Leaving` that it `changed`, and say that it was found.
4. Take the draft away once the text is saved, and every draft as the person
   signs out.

The session's storage is there after another site was gone to and back in the
same tab, and is gone with the tab. A link in a mail opens another tab, which
does not have it: use the browser's local storage there, and mind that
everybody who uses that browser can read it.

## The draft that is always kept

A phone may end a page that is hidden and tell it nothing. So write the same
draft on `visibilitychange`, as the page is hidden, whether or not a session
ended. The question a browser asks as a tab closes is a courtesy over that:

<!-- from: crates/lunarlight/tests/page.rs -->

```rust
assert_eq!(note.leaving.borrow_mut().leave(Way::Close), Leave::Browser);
```

`Leaving` answers so only while something is not saved. In an application of
Leptos `use_unsaved` listens for that long and no longer.

## Someone saved before

A text that waited may meet a newer one. Send the version it was written over,
and read the answer that says so as an answer, by `or` with its status: the
page then shows both. [`client`](../components/apps.md#client) has an example.
