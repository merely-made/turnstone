use std::path::Path;

use gemot_site::folder::{
    Folder, MAX_FOLDER_BYTES, MAX_FOLDER_FILES, folder_address, folder_body, pack_folder,
};
use gemot_site::folder_reading::media_type_of;
use gemot_site::named::{name_folder, pack_named_folder};

use super::clip_edition::SHARING_TOOL;
use super::clip_sharing::write_shared;
use super::{ClipSigning, ForPeople, SharedClip};

type Files = Vec<(String, String, Vec<u8>)>;

fn hidden(name: &str) -> bool {
    name.starts_with('.') || ["thumbs.db", "desktop.ini"].contains(&name.to_lowercase().as_str())
}

fn read_into(files: &mut Files, held: &mut u64, folder: &Path, under: &str) -> Result<(), String> {
    let refused = |error: std::io::Error| format!("{}: {error}", folder.display());
    for entry in std::fs::read_dir(folder).map_err(refused)? {
        let entry = entry.map_err(refused)?;
        let name = (entry.file_name().into_string())
            .map_err(|name| format!("{} has a name that can't be shared", name.display()))?;
        let kind = entry.file_type().map_err(refused)?;
        if hidden(&name) || kind.is_symlink() {
            continue;
        }
        let path = format!("{under}{name}");
        if kind.is_dir() {
            read_into(files, held, &entry.path(), &format!("{path}/"))?;
            continue;
        }
        *held += entry.metadata().map_err(refused)?.len();
        if files.len() == MAX_FOLDER_FILES || *held > MAX_FOLDER_BYTES as u64 {
            return Err(format!(
                "A shared folder can hold {MAX_FOLDER_FILES} files and {} MB",
                MAX_FOLDER_BYTES / (1024 * 1024)
            ));
        }
        let bytes = std::fs::read(entry.path()).map_err(refused)?;
        files.push((path.clone(), media_type_of(&path).into(), bytes));
    }
    Ok(())
}

/// Reads a folder to share. Links and names starting with a dot are left out.
pub fn folder_from(source: &Path) -> Result<Folder, String> {
    let title = source.file_name().unwrap_or_default().to_string_lossy();
    let mut files = Vec::new();
    read_into(&mut files, &mut 0, source, "")?;
    if files.is_empty() {
        return Err("That folder has no files to share".into());
    }
    Folder::new(&title, files).map_err(|error| error.to_string())
}

/// Signs `source` as one file inside `online`, the folder that is put online.
/// With `people`, only they can open it.
pub fn share_folder(
    signing: &ClipSigning,
    source: &Path,
    online: &Path,
    people: Option<&ForPeople>,
    created_ms: u64,
) -> Result<SharedClip, String> {
    let real = |path: &Path| path.canonicalize().map_err(|error| error.to_string());
    if real(online)?.starts_with(real(source)?) {
        return Err("Choose a folder to put online that isn't inside the one you share".into());
    }
    let folder = folder_from(source)?;
    if let Some(people) = people {
        return share_made(signing, &folder, people, online, created_ms);
    }
    let body = folder_body(&folder, SHARING_TOOL, created_ms).map_err(|e| e.to_string())?;
    let (publisher, edition, operation) = signing.sign_edition(&body)?;
    let file = pack_folder(&[operation], &folder).map_err(|error| error.to_string())?;
    write_shared(folder_address(publisher, edition), file, online, None)
}

/// Signs `folder` as one file that only `people` can open.
pub fn share_made(
    signing: &ClipSigning,
    folder: &Folder,
    people: &ForPeople,
    online: &Path,
    created_ms: u64,
) -> Result<SharedClip, String> {
    let (publisher, edition, operation, content) = signing.sign_made(|author| {
        let content = name_folder(author, &people.readers, folder, SHARING_TOOL, created_ms)
            .map_err(|error| error.to_string())?;
        Ok((content.body.clone(), content))
    })?;
    let file = pack_named_folder(&[operation], &content).map_err(|error| error.to_string())?;
    write_shared(
        folder_address(publisher, edition),
        file,
        online,
        Some(people),
    )
}
