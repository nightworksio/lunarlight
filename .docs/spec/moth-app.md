# Lunarlight — specification, a Moth application's app in the browser

Part of [Moth's specification](moth.md), which says what an application
is made of; this part says how it serves a built single-page app.

What an app is, how long each file of it is kept, its encodings and the
policy of its page are [`spa`](l2-app.md)'s, a component of the kit.
`moth-spa` joins it to an application.

- **A route for each.** `AppSpa::spa` adds a `GET` route for each file and
  each path of a checked `Site`. They are in the application's list of routes
  and there is no fallback, so a path that is neither the app's nor another
  route's is the application's own `404`, and another method its `405`.
- **What hides another.** A route written as a path of the app is refused as
  the application is built, by the kind `repeated`, whichever was added
  first. Text is tried before a parameter, as for any route, so a file is
  found before a path of a template.
- **Groups.** An app is added in no group, or in one with no prefix, whose
  guards and limits hold it. In a group with a prefix it is refused as
  `prefixed`: its paths are the addresses its page names, which its build
  wrote.
- **Headers.** Each answer carries the app's security headers in place of the
  application's. `Strict-Transport-Security` is the application's.
- **What it does not guard.** The page is a public file. What a person may
  see is held by the API it asks.

## Hosts

Every host serves an app from the memory of the program: the core answers it,
and a host sends what the core answers.

| Host | What it does better itself | How the two stand together |
|---|---|---|
| Cloudflare Workers | its static assets are answered near the visitor and run no Worker | the hashed files are its assets, and the Worker answers the page |
| A native process | nothing: a proxy or a CDN in front keeps the hashed files, as their `Cache-Control` lets it | as it is |
| Spin | its file server answers from the component's files | the hashed files on a route of the file server, the page from the application |
| Fastly Compute | its cache keeps an answer of a backend, and a run holds its files in its package's memory | a CDN's cache in front, as for a process |
| AWS Lambda | nothing: an answer is 6 MB at most, in base64 | a bucket behind a CDN for a module past that |

A platform's own files are answered before the application is asked, with
the platform's headers. So the page is kept in the application: its policy is
made of it, and a platform that answers an unknown path with the page answers
`200` for an API's misspelt path. The files a platform has and the page are
put in place together, from one build.

A host that builds the application for each request reads the app from the
[list its build wrote](l2-app.md#the-list-of-a-build), and hashes nothing.
