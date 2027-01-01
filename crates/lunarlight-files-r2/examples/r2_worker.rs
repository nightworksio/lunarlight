//! The suites every store of objects and every implementation of the files
//! port pass, as a module for a Worker, which `workerd.rs` runs inside
//! workerd over an R2 bucket, and `node.rs` in Node over a fake of one,
//! those of the store and of the files twice, the second time over what the
//! first left. The suites pass an implementation that says it has no
//! listing, so the module also holds the bucket to listing and walking what
//! they left in it.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub(crate) mod worker {
    use lunarlight_files::{
        Below, Cursor, Files, FilesError, FilesErrorKind, Kept, OpenedFiles, Place, StagedFiles,
        Walk,
    };
    use lunarlight_files_r2::{R2Files, R2Objects};
    use lunarlight_testkit::conformance::{
        files_conformance, objects_conformance, opened_conformance, parted_conformance,
        ranged_conformance, staged_conformance,
    };
    use lunarlight_testkit::hosted::{kind_alone, said};
    use wasm_bindgen::prelude::*;

    /// Whether `files` lists its root and walks the files below it, a page
    /// of one file and then the page after it: what the suite left. The
    /// cursor of the page is one `other`, a bucket called otherwise, refuses.
    async fn lists(files: &R2Files, other: &R2Files) -> Result<(), String> {
        let told = |refused: FilesError| refused.to_string();
        let listed = files.list(Place::Root, 1000).await.map_err(told)?;
        if listed.is_none_or(|listed| listed.is_empty()) {
            return Err("the root of the bucket was listed as holding nothing".to_owned());
        }
        let walk = Walk::deep().by(1);
        let unwalked = || "a page of one file below the root was not walked".to_owned();
        let first = files.walk(Place::Root, walk, &Cursor::start()).await;
        let first = first.map_err(told)?.ok_or_else(unwalked)?;
        let (Some(next), 1) = (first.next(), first.found().len()) else {
            return Err(unwalked());
        };
        let strayed = other.walk(Place::Root, walk, next).await;
        if !strayed.is_err_and(|refused| refused.reason() == FilesErrorKind::BadCursor) {
            return Err("a bucket called otherwise took the cursor of a walk".to_owned());
        }
        let second = files.walk(Place::Root, walk, next).await.map_err(told)?;
        let follows = |second: &lunarlight_files::Walked| {
            second.found().len() == 1 && second.found() != first.found()
        };
        if second.as_ref().is_some_and(follows) {
            Ok(())
        } else {
            Err("the page after the first names no other file".to_owned())
        }
    }

    /// Whether a file longer than a part lands whole, and a sweep is refused.
    async fn in_parts(files: &R2Files) -> Result<(), String> {
        let told = |failed: FilesError| failed.to_string();
        let at = Below::new("lunarlight-conformance/in-parts").map_err(|bad| bad.to_string())?;
        let whole = vec![7_u8; (8 << 20) + 3];
        let mut staged = files.stage(&at, Kept::PRIVATE).await.map_err(told)?;
        for piece in whole.chunks(3 << 20) {
            staged.add_boxed(piece.to_vec()).await.map_err(told)?;
        }
        staged.land_boxed().await.map_err(told)?;
        if files.read(&at, 9 << 20).await.map_err(told)?.as_ref() != Some(&whole) {
            return Err("a file in parts did not land whole".to_owned());
        }
        let opened = files.open(&at).await.map_err(told)?;
        let mut opened = opened.ok_or("a file in parts was not opened")?;
        let mut first = 0_u64;
        for piece in whole.chunks(1 << 20) {
            let read = opened.read_boxed(first, u64::MAX).await.map_err(told)?;
            if read != piece {
                return Err("a file in parts was not read in its pieces".to_owned());
            }
            first = first.saturating_add(1 << 20);
        }
        files.remove(&at).await.map_err(told)?;
        let swept = files.clone().sweeping_the_whole_store();
        let swept = swept.sweep(std::time::UNIX_EPOCH, 1).await;
        if !swept.is_err_and(|refused| refused.reason() == FilesErrorKind::Unsupported) {
            return Err("a sweep was answered, and R2 names nothing to sweep".to_owned());
        }
        Ok(())
    }

    /// Runs the suite over `bucket` twice, and answers what failed,
    /// whether the bucket lists and walks what it holds, and whether it
    /// shows more of itself than its kind.
    #[wasm_bindgen]
    pub async fn conformance(bucket: JsValue) -> String {
        let other = R2Files::new(R2Objects::new(bucket.clone(), "other"));
        let objects = R2Objects::new(bucket, "suite");
        let shown = kind_alone(&objects, "R2Objects");
        let mut stored = Vec::new();
        for _ in 0..2 {
            stored.push(objects_conformance().run(&objects).await);
            stored.push(ranged_conformance().run(&objects).await);
            stored.push(parted_conformance().run(&objects).await);
        }
        let files = R2Files::new(objects);
        let first = files_conformance().run(&files).await;
        let again = files_conformance().run(&files).await;
        let staged = staged_conformance().run(&files).await;
        let opened = opened_conformance().run(&files).await;
        let lists = lists(&files, &other).await;
        stored.extend([first, again, staged, opened]);
        let mut ran: Vec<Result<(), String>> = stored
            .into_iter()
            .map(|ran| ran.map_err(|failed| failed.to_string()))
            .collect();
        ran.extend([in_parts(&files).await, lists, shown]);
        said(ran)
    }
}
