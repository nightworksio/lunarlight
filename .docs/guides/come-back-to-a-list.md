# Coming back to a list

A person walks far down a long list, opens a row, and goes back. The page is
made anew, and its list starts at the first row. A `Mark` brings it back to
where they were: the row that was active is active again, and stands as far
down the view as it did, before any row has been measured.

## Reading it and giving it back

`mark` reads it from the list and the view, and `resume` is given it by a
list made anew:

```rust
let mark = list.mark(&view(&scroller, 0));

// Later, in a page that was loaded again.
let mut list = List::new("messages", Role::Listbox, keys, 32)?;
let back = list.resume(&mark, view(&scroller, 0).height);
```

The list is then drawn, scrolled to `back.top`, and drawn there. It is drawn
first because a browser scrolls an element no further than it is high. Rows
are measured after that as in any list.

- **Give it once the rows are there.** A list that has none yet answers that
  it is `emptied`. Hold on to the mark, and give it again with the rows.
- **Filter first.** Where the page's filter is in its address, make the list
  of the rows it leaves, and then resume.
- **A row that is gone** hands its place to a neighbour, and `back.moved`
  names it. Say so where that matters to the person.
- **The focus is yours to place.** Tab comes to the row. Where the list is
  what the page is for, put the focus on it as the page opens.

## Where to keep it

A mark is some twenty rows, their keys and heights. In TypeScript it is a
plain object, and `markOf` reads one that was kept. In Rust `mark_value` of
`lunarlight-dom` writes that object and `mark_of` reads it. The engine keeps
it nowhere itself.

Read it by those and by nothing else: what is found there may be an older
page's, or changed by the person, and then they answer nothing.

| Place | Good for |
|---|---|
| the session's storage, under a name in the history's state | back, forward and a reload |
| the history's state itself | back and forward, where it is written before the page is left |
| the address | a link to one row |

The session's storage is the one to take. Give each entry of the history a
name of its own in its state as the page opens, so that a list that was gone
to twice has two places. Write the mark under that name on `pagehide`, and on
`visibilitychange`, which is often the last a phone tells a page.

A history's state that is written on `pagehide` is not kept over a reload in
Chrome, so a mark that is kept there is written as the list is walked.

An address holds the key of the row and no more. It says nothing of a view,
so `go` to the row, and scroll to what `reveal` answers.

## What a browser does by itself

A browser may keep a whole page and show it as it was left. Then the list
lives on, and nothing is to be brought back. It does so when it likes, so a
page cannot count on it.

[The example page](../../crates/lunarlight-dom/examples/page.rs) does all of
this, and CI goes back to it and loads it again in Chrome.
