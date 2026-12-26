//! Files staged in a store of objects, as uploads in parts.

use std::time::SystemTime;

use crate::{
    Below, DynStaged, FilesError, FilesErrorKind, Kept, ObjectFiles, Objects, ObjectsError,
    PartedObjects, Place, Staged, StagedFiles, Unfinished,
};

/// The most parts an upload has, as S3 and R2 number them.
const MOST_PARTS: usize = 10_000;

/// A file staged in the store: its last bytes, kept until they are a part,
/// and the parts the store has.
struct StagedObject<O> {
    files: ObjectFiles<O>,
    path: Below,
    /// The bytes that are no whole part yet.
    held: Vec<u8>,
    /// What the store calls the upload, once there was a part to put: a file
    /// of less is put whole.
    upload: Option<String>,
    /// The tag of each part, in order.
    tags: Vec<String>,
    /// Whether it landed or was given up on, and while a call is under way: one
    /// its caller let go of half-way is not known to have put anything, so
    /// nothing is put after it.
    spent: bool,
}

impl<O: Objects + PartedObjects> StagedObject<O> {
    /// Begins a call, where the file is still being written: the file is spent
    /// until the call says it is not.
    fn begun(&mut self) -> Result<(), FilesError> {
        if std::mem::replace(&mut self.spent, true) {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                &self.path,
                "the file is no longer being written",
            ));
        }
        Ok(())
    }

    /// Puts `contents` as the next part, the upload begun with the first.
    async fn put(&mut self, contents: Vec<u8>) -> Result<(), ObjectsError> {
        let number = self.tags.len().saturating_add(1);
        let number = u16::try_from(number).ok().filter(|_| number <= MOST_PARTS);
        let number = number.ok_or_else(|| {
            ObjectsError::new(
                FilesErrorKind::TooLarge,
                format_args!("an upload has at most {MOST_PARTS} parts"),
            )
        })?;
        let (store, key) = (self.files.objects(), self.path.as_str());
        if self.upload.is_none() {
            self.upload = Some(store.begin(key).await?);
        }
        let upload = self.upload.as_deref().unwrap_or_default();
        let tag = store.put_part(key, upload, number, contents).await?;
        self.tags.push(tag);
        Ok(())
    }

    /// Puts each whole part of what is held.
    async fn put_whole_parts(&mut self) -> Result<(), ObjectsError> {
        let part = self.files.objects().part_bytes().max(1);
        let rest = self.held.len().checked_rem(part).unwrap_or_default();
        let rest = self.held.split_off(self.held.len().saturating_sub(rest));
        let whole = std::mem::replace(&mut self.held, rest);
        for contents in whole.chunks(part) {
            self.put(contents.to_vec()).await?;
        }
        Ok(())
    }

    /// Puts what is held at the file's place: as the last part, the parts
    /// then joined, or whole where the file was no longer than a part.
    async fn put_rest(&mut self) -> Result<(), ObjectsError> {
        let rest = std::mem::take(&mut self.held);
        if self.upload.is_none() {
            return self.files.objects().put(self.path.as_str(), rest).await;
        }
        if !rest.is_empty() {
            self.put(rest).await?;
        }
        let upload = self.upload.as_deref().unwrap_or_default();
        let store = self.files.objects();
        store.join(self.path.as_str(), upload, &self.tags).await
    }

    /// Lets go of the upload, where one was begun.
    async fn given_up(&mut self) -> Result<(), ObjectsError> {
        self.held = Vec::new();
        match self.upload.take() {
            Some(upload) => {
                let store = self.files.objects();
                store.let_go(self.path.as_str(), &upload).await
            }
            None => Ok(()),
        }
    }

    /// What `done` came to, of the file: a refusal gives it up, which the
    /// store is told of, and the refusal is the one to report.
    async fn settled(&mut self, done: Result<(), ObjectsError>) -> Result<(), FilesError> {
        match done {
            Ok(()) => Ok(()),
            Err(error) => {
                self.given_up().await.ok();
                Err(error.at(&self.path))
            }
        }
    }
}

impl<O: Objects + PartedObjects + Send> Staged for StagedObject<O> {
    async fn add(&mut self, piece: Vec<u8>) -> Result<(), FilesError> {
        self.begun()?;
        self.held.extend(piece);
        let put = self.put_whole_parts().await;
        self.settled(put).await?;
        self.spent = false;
        Ok(())
    }

    async fn land(&mut self) -> Result<(), FilesError> {
        self.begun()?;
        let put = self.put_rest().await;
        self.settled(put).await
    }

    async fn abandon(&mut self) -> Result<(), FilesError> {
        self.begun()?;
        let given_up = self.given_up().await;
        given_up.map_err(|error| error.at(&self.path))
    }
}

/// A file is staged as an upload in parts, which holds one part of it at a
/// time and shows nothing at its key until it lands. One no longer than a
/// part is put whole.
///
/// The store is asked nothing as one is let go of, so what a client that went
/// leaves behind is swept with what a crash does.
///
/// A store does not say which program began an upload, so a sweep takes away
/// what its maker said is the program's: what is below
/// [`ObjectFiles::sweeping_below`]'s directory, or every upload of the store,
/// with [`ObjectFiles::sweeping_the_whole_store`]. Told neither, it is refused
/// as [`Unsupported`](FilesErrorKind::Unsupported), and the store is asked
/// nothing.
impl<O> StagedFiles for ObjectFiles<O>
where
    O: Objects + PartedObjects + Clone + Send + 'static,
{
    async fn stage(&self, path: &Below, kept: Kept) -> Result<Box<dyn DynStaged>, FilesError> {
        self.made_for(path, kept).await?;
        Ok(Box::new(StagedObject {
            files: self.clone(),
            path: path.clone(),
            held: Vec::new(),
            upload: None,
            tags: Vec::new(),
            spent: false,
        }))
    }

    async fn sweep(&self, before: SystemTime, most: usize) -> Result<usize, FilesError> {
        let store = self.objects();
        let refused = |error: &ObjectsError| error.over(Place::Root);
        let Some(prefix) = self.swept() else {
            return Err(refused(&ObjectsError::unsupported(
                "nothing says which of the store's uploads are this program's",
            )));
        };
        let (mut swept, mut after) = (0_usize, None::<Unfinished>);
        for _ in 0..Self::MOST_ASKS {
            let named = store.unfinished(prefix, after.take()).await;
            let named = named.map_err(|error| refused(&error))?;
            let Some(last) = named.last().cloned() else {
                return Ok(swept);
            };
            // A store that names more than it was asked is not trusted with
            // what it names.
            let ours = |left: &&Unfinished| left.key.starts_with(prefix) && left.begun < before;
            for left in named.iter().filter(ours) {
                if swept >= most {
                    return Ok(swept);
                }
                let gone = store.let_go(&left.key, &left.upload).await;
                gone.map_err(|error| refused(&error))?;
                swept = swept.saturating_add(1);
            }
            after = Some(last);
        }
        Ok(swept)
    }
}
