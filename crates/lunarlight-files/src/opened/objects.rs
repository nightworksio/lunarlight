//! Files read from a store of objects, a range at a time.

use crate::{
    Below, DynOpened, FilesError, ObjectFiles, Objects, Opened, OpenedFiles, RangedObjects, Version,
};

/// A file opened in the store: which object it is.
struct OpenedObject<O> {
    objects: O,
    path: Below,
    version: Version,
}

impl<O: RangedObjects + Send> Opened for OpenedObject<O> {
    fn version(&self) -> Version {
        self.version.clone()
    }

    async fn read(&mut self, first: u64, most: u64) -> Result<Vec<u8>, FilesError> {
        let length = self.version.holds(first, most);
        let length = length.min(self.objects.piece_bytes());
        if length == 0 {
            return Ok(Vec::new());
        }
        let (key, tag) = (self.path.as_str(), self.version.tag.as_str());
        let piece = self.objects.get_piece(key, tag, first, length).await;
        piece.map_err(|error| error.at(&self.path))
    }
}

/// A file is read as ranges of its object, each asked for by the tag the
/// object had as the file was opened, so an object put in its place is never
/// read as the rest of it: the store holds the old one no more, and the read is
/// refused as [`Changed`](crate::FilesErrorKind::Changed).
impl<O> OpenedFiles for ObjectFiles<O>
where
    O: Objects + RangedObjects + Clone + Send + 'static,
{
    async fn open(&self, path: &Below) -> Result<Option<Box<dyn DynOpened>>, FilesError> {
        let stored = self.objects().stored(path.as_str()).await;
        let Some(version) = stored.map_err(|error| error.at(path))? else {
            self.nothing_at(path).await?;
            return Ok(None);
        };
        Ok(Some(Box::new(OpenedObject {
            objects: self.objects().clone(),
            path: path.clone(),
            version,
        })))
    }
}
