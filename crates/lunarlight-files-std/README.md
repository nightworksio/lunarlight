# lunarlight-files-std

Layer 3, edges, adapter: the `Files` port of `lunarlight-files` over a
directory of the host's file system.

`Directory` is rooted at a directory the caller names and trusts, and
reaches nothing outside it. The root is opened as it is named, links in
its own path included; every step below it is opened through the handle
of the one above it and never through a link, so a link put on the way,
even between one step and the next, is refused rather than followed.

A call the system says would wait, was cut short or took too long
(`EAGAIN`, `EINTR`, `ETIMEDOUT`) is `FilesErrorKind::Unavailable`, and
asking again later may pass; every other is refused in its words.

- A read opens the file without following a link at its name and without
  waiting on a pipe put there, takes it only where it is a plain file,
  and reads at most the bound it is handed, refusing a larger file
  rather than cutting it short. A file with more than one name is
  refused unless the caller lets it be read
  (`Directory::refusing_hard_links`): a hard link is a way to hand a
  reader a file it may read and the link's writer may not.
- A write makes a new file under a hidden name of its own beside the
  target, gives it its mode exactly, flushes it, renames it over the
  target and flushes the directory, so a reader sees the old file or the
  new one whole, a crash keeps one of them, and a link standing at the
  name is replaced and not written through. A write that fails takes its
  own file away.
- The hidden name is `.<name>.<writer>.<process>.<count>.writing`, the
  file's own name cut where that would be too long. The writer is who
  `Directory::writing_as` says the program is, and `_` where nothing
  does. No file is written, made or moved to a name of that form, so
  nobody's file is taken for one.
- One left by a process that died mid-write holds a copy of what it was
  writing, made as the write asked. `Directory::sweep_blocking` takes
  away, once it is old, one of the program's own writer: another's stays,
  unless `Directory::sweeping_every_writer` asks for them all.
- A file staged is written a piece at a time under such a name, held open
  beside its place, and lands as a write does: flushed, renamed over the
  target, and its directory flushed. One let go of before is taken away at
  once.
- A file is read a piece at a time through the handle it was opened by, as
  a read opens one, so another file moved in its place changes nothing for
  its reader. One written over where it stands is looked at after each
  piece, and refused as changed: by when it was last written, as finely as
  the file system keeps that, and by its length.
- A removal takes the name away through its directory's handle.
- A file made only where none is is written whole under a hidden name,
  as a write's is, and given its own name in one step that refuses to
  replace: of two callers one wins, and whatever stands at the name, a
  link among it, is left as it is.
- A move is one rename between the handles of the two directories that
  refuses to replace. What is moved is looked at first and refused
  unless it is a plain file or a directory, and what landed is held to
  what was looked at and put back where anything else was swapped in.
- A directory is made through the handle of the one above it and opened
  as every step is, so a file or a link at its name is refused.
- A directory is taken away through the handle of the one above it,
  by the one call that takes away only a directory that holds nothing
  and never a link at its name, `unlinkat` with `AT_REMOVEDIR` on Unix.
  Elsewhere its name is looked at first, as every step is.
- A path is asked whether something stands at it, and when it was last
  changed, by a look through its directory's handle that opens nothing,
  so a pipe or a device put there is never waited on. A link there is
  refused.
- A listing reads the names of a directory reached as every step is,
  holds them to a bound as it reads, and names what stands at each
  without following it.
- A walk lists the directory and, where it goes deep, each directory
  below it in turn, and names the files in the order of the bytes of
  their paths, a page at a time. A link, a pipe or a device is named
  as what is neither a file nor a directory, a link to a directory
  among them, and nothing is read through one. A page reads the names
  of the directories on its way again, within twice as many names as
  the walk names files, and a name that is no text refuses the walk
  as it refuses a listing. The cursor of a page is bound to the root's
  path as it was given, which is written in no cursor.

Beside the ports, `Directory::create_open` makes a file only where none
is and hands back its handle, for a caller that writes more than it
holds in memory. That file stands at its name from the start and fills
as it is written, so a reader may see part of it.

`Directory::unpack` unpacks a tar archive below the directory, or
a gzipped one where the caller says so, read out of gzip within bounds
first. The archive is read whole, by `lunarlight-tar` and within its
limits, so one with a path that climbs out, or a size it does not hold,
is refused before anything is made.

An archive's names are a stranger's on every platform, so each is held
to `Names::Everywhere` unless the
caller says otherwise:
a name of any script, with no drive, no `:`, no device such as `CON`,
none that ends in `.` or a space, no control character and none that
turns the direction it is shown in.

`Names::Portable` holds them to printable ASCII as well. Taking any name
still leaves out, on a platform that is not Unix, every name Windows
does not take as a file's.

Two names the disk holds to be one file, by case or by how an accent is
written, are one path named twice: the second is refused as taken, by
the disk itself, unless the caller has files replaced.

Then each file and directory is made through the same calls as any
write, a file only where nothing stands unless the caller has it
replaced. A link, a device and a pipe are never made: an archive that
holds one is refused, or the entry is passed over and told, as
`Unpack` says.

Unpacking stops at the first entry that is refused, and what it made
stays: unpack into a directory of its own, then move it into place.

## Each platform

- **Unix** gets all of the above, through `openat`, `mkdirat`, `renameat`
  and `unlinkat` with `O_NOFOLLOW`, `O_NONBLOCK` and `O_CLOEXEC`. The
  step that refuses to replace is `renameat2` with `RENAME_NOREPLACE` on
  Linux and `renameatx_np` with `RENAME_EXCL` on Apple's systems; a file
  system that has neither refuses a move and a file made only where none
  is as unsupported. Any other Unix has no such rename: a move is
  refused as unsupported there, and a file is made only where none is by
  a hard link from its hidden name, so it has two names for a moment.
- **Windows** has no flag that refuses a link on the way, so each step
  there is looked at first and refused where it is a link, a junction
  among them: a link put on the way between the look and the open is not
  seen. The file a read opens is opened as the link itself where one
  stands at its name, and refused, and a file is made new as the link
  itself too, which finds its name taken, so the last step has no such
  moment: a link that points at nothing has no file made where it points.
  A mode means nothing there and is not set, whose a directory is is not
  asked, and a file's names are not counted: the access list a file takes
  from its directory says who reads it. A rename replaces the target, and
  the directory is not flushed, which Windows has no call for. The
  standard library has no rename that refuses to replace, so a move is
  refused as unsupported, and a file is made only where none is by a
  hard link from its hidden name, which a file system without hard links
  refuses.
- **Any other platform**, WASI among them, is read the way Windows is,
  with no flag for the last step either.
- **Every platform but Unix** also holds each segment of a path, as it
  steps down, to what the platform reads as one name, whatever checked
  the path before. One it reads as a drive, as a drive and a name or as
  two steps is refused. So is one Windows does not take as a file's: one
  with a `:`, which names a stream of a file, a device's name, such as
  `NUL` or `con.txt`, and one that ends in `.` or a space, which Windows
  drops.

## Where it is tested

The tests run on Linux and on Windows, so what Windows does is held on
Windows itself: a link and a junction on the way and at a name, a link
that points at nothing, and the names it does not take as a file's.

The way Windows is walked is tested on Unix too, with what the platform
answers there given by the test. Modes, whose a directory is, pipes, a
file's names counted and a move are Unix's, and tested there alone.
Nothing is run on WASI.

## Waiting

The work is done when a method of the port is called, on the thread that
calls it, and the future it answers is ready: no runtime is named here,
so none is asked for a thread of its own. A program on an async runtime
that must not hold a worker for a disk's time calls the `…_blocking`
methods from its runtime's thread for blocking work.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
