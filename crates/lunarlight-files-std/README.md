# lunarlight-files-std

Layer 3, edges, adapter: the `Files` port of `lunarlight-files` over a
directory of the host's file system.

`Directory` is rooted at a directory the caller names and trusts, and
reaches nothing outside it. The root is opened as it is named, links in
its own path included; every step below it is opened through the handle
of the one above it and never through a link, so a link put on the way,
even between one step and the next, is refused rather than followed.

A call the system says would wait, was cut short or took too long (`EAGAIN`,
`EINTR`, `ETIMEDOUT`) is `FilesErrorKind::Unavailable`, and asking again
later may pass; every other is refused in its words.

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
- A directory made on the way is flushed in the one above it, so the file
  is not lost with its directory. A power cut after an answer of `Ok` takes
  nothing of it back, a removal among them, on a disk that keeps what it was
  told to flush. That is one flush for the file, one for its directory and
  one for each directory that was made: none for one that was there, which
  is on the disk as far as whoever made it asked.
- Where a directory could not be flushed, what was asked is done and the
  refusal is
  `FilesErrorKind::Unflushed`:
  it may not survive a power cut. After any other refusal of a write the
  old file is there as it was.
- What root makes is root's, unless the write asks for the owner of its
  directory (`Kept::inheriting_owner`). Then a file, and each directory
  made on the way, is given the owner and the group of the directory it
  is in, by its own handle, and a file before it has its name. So nothing
  that was put at a name meanwhile is given away.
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
- A removal takes the name away through its directory's handle, and flushes
  the directory.
- A file is written over where it stands by
  `Directory::overwrite_blocking` alone, for one that cannot be
  replaced: through no link, once its handle is known to be of a plain
  file. That one write may be seen half done.
- A file made only where none is is written whole under a hidden name,
  as a write's is, and given its own name by a step that refuses to
  replace: of two callers one wins, and whatever stands at the name, a
  link among it, is left as it is.
- A move is one rename between the handles of the two directories that
  refuses to replace, where the file system has it. What is moved is
  looked at first and refused unless it is a plain file or a directory,
  and what landed is held to what was looked at and put back where
  anything else was swapped in.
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
  without following it. One of a directory with a name that is no text is
  refused, unless `Directory::with_no_text` has such a name passed
  over or told.
- A walk lists the directory and, where it goes deep, each directory
  below it in turn, and names the files in the order of the bytes of
  their paths, a page at a time. A link, a pipe or a device is named
  as what is neither a file nor a directory, a link to a directory
  among them, and nothing is read through one. A page reads the names
  of the directories on its way again, within twice as many names as
  the walk names files, and a name that is no text refuses the walk
  as it refuses a listing, or is left out where a listing does not
  refuse it. The cursor of a page is bound to the root's
  path as it was given, which is written in no cursor.

Beside the ports, `Directory::create_open` makes a file only where none
is and hands back its handle, for a caller that writes more than it
holds in memory. That file stands at its name from the start and fills
as it is written, so a reader may see part of it.

`Directory::unpack` unpacks a tar archive below the directory, or
a gzipped one where the caller says so, read out of gzip within bounds
first. `Directory::unpacking` takes one as it arrives, by the same rules.

Either puts all of an archive in its place, or nothing. Each entry is made
under a hidden directory first, where nobody else reads it, and is moved
once the archive ended and every name it is to have was looked at. What a
process that died left there is taken away by a sweep, once the newest in
it is old.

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

Each file and directory is made through the same calls as any write, and
writes over no file unless the caller has it replaced. A link, a device, a
pipe and an entry of a type that is not read are never made: an archive that
holds one is refused, or the entry is passed over and told by its name and
its kind, as `Unpack` says. An entry whose path leaves the directory refuses
the archive either way.

- **Modes.** Of an archive's mode only whether a file is run is taken, unless
  `Unpack::permissions` asks for its permission bits. The set-user, set-group
  and sticky bits are never taken.
- **Owners and times** are the archive's where `Unpack::owners` and
  `Unpack::times` ask for them, each given by the handle of what was made.
  Root alone gives a file away.
- **Names that are no text** refuse the archive, unless `Unpack::no_text` has
  them passed over and told, or made as they are on a Unix disk.
- **What it costs.** A flush for each file, one for each directory made, and
  one for each that something went into.

## Where no rename refuses to replace

Linux and Apple's systems have a rename that refuses to replace, and a
file system may still not know it, as NFS does not. There, and on every
other platform, a file made only where none is and a move take the next
of these that the file system has. None of them replaces what stands at
the name, and none shows a file half written.

1. **A hard link**, for a file. It has both names until the old one is
   taken away, which is the next step.
   - A crash between the two leaves both. Of a file made new the old one
     is its hidden name, which a sweep takes away, and a read of the file
     takes no notice of it. Of a move both are the file, whole, and the
     move asked again answers that its name is taken.
   - A file moved so has two names for that moment, and a read that
     refuses such a file refuses it.
   - So is a file made new, in a directory somebody else may write: a name of
     theirs could pass for the hidden one. Whoever keeps files such a directory
     shares, as a claim of several users, reads them with
     `Directory::refusing_hard_links``(false)`.
2. **The name taken first**, by an empty file or directory made only
   where nothing stands, and then the rename over that. It is for a
   directory, which has no hard links, and for a file system without
   them, as exFAT on a Mac.
   - A file that is to be named whole (`Kept::named_whole`), as a claim's
     is, is refused here, as unsupported, with nothing made.
   - For that moment a reader finds the file empty, or the directory, and
     a crash there leaves it so. What was to be moved stands whole at its
     old name. The name is taken from then on, until somebody removes
     what is empty.
   - Whoever writes over the empty file in that moment is looked for, and
     what they wrote is left. Between that look and the rename nothing
     holds them off, so of two writers in that moment the last one stands.
     A directory is renamed over an empty one alone, which the system
     holds to.

## Where another may write the directory

A program that runs as root, or as somebody else than the owner of the
directory, goes by handles. A directory on the way and the hidden one an
archive is made in are each opened once, and it is that handle that is asked
whose it is, gone into, given away or has its mode changed. A name that is
swapped between two steps changes nothing of it.

No system takes a name away, or moves what stands at one, by a handle. This
remains there, for whoever may write the directory:

- **A file's name.** They may put another file at it as soon as it is there,
  and at the hidden name before, as the directory is theirs to change. Its
  owner and its mode were given to the one that was made.
- **A removal** takes what stands at the name by then, which they could take
  away themselves. The hidden directory is taken away by its name where that
  is still its own, and only where it holds nothing.
- **A move back**, after a refusal, is looked at once it is back. What was
  somebody else's goes out again, and is left aside where it cannot.
- **Access lists** that a directory passes on to what is made in it, as on
  Apple's systems and NFS, give rights that no mode takes away.

Windows reaches every name by its path again, so there each of these names
may be swapped between a look and the step after it.

## Each platform

- **Unix** gets all of the above, through `openat`, `mkdirat`, `renameat`
  and `unlinkat` with `O_NOFOLLOW`, `O_NONBLOCK` and `O_CLOEXEC`. The
  step that refuses to replace is `renameat2` with `RENAME_NOREPLACE` on
  Linux and `renameatx_np` with `RENAME_EXCL` on Apple's systems. No
  other Unix has one.
- **Windows** has no flag that refuses a link on the way, so each step
  there is looked at first and refused where it is a link, a junction
  among them: a link put on the way between the look and the open is not
  seen. The file a read opens is opened as the link itself where one
  stands at its name, and refused, and a file is made new as the link
  itself too, which finds its name taken, so the last step has no such
  moment: a link that points at nothing has no file made where it points.
  A mode means nothing there and is not set, whose a directory is is not
  asked and nothing is given away, and a file's names are not counted:
  the access list a file takes from its directory says who reads it.
- **Windows' renames** replace: the standard library asks for that, and
  has no safe call that does not. So a file made new and a file moved
  take the hard link, which `CreateHardLinkW` makes on NTFS and refuses
  where the name exists. FAT has none, and `ReFS` has none in its older
  versions: there the name is taken first, as it is for every directory.
  A rename goes over an empty directory from Windows 10 1607 on, on a file system that knows
  such a rename, NTFS among them: anywhere else a directory is not
  moved, and is refused with nothing changed.
- **Windows flushes no directory**, and has no call for it that the
  standard library makes. The bytes of a file are flushed before it has
  its name. That the name itself is on the disk is not known, so what is
  answered as written there is in its place and may not survive a power
  cut, and no refusal says so.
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
answers there given by the test. Modes, whose a directory is, pipes and
a file's names counted are Unix's, and tested there alone. What root
gives away, and a file system without one of the steps above, are calls a
test answers, and root itself gives files away in a run of its own. Nothing
is run on WASI.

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
