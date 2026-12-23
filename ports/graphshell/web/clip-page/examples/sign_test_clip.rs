use gemot_site::clip::{ClipPayloadV1, clip_address, clip_body};
use gemot_site::clip_file::{ClipLink, pack_clip};
use gemot_site::editions::{EditionLimits, EditionWriter, SigningKey, verify_edition_chain};
use gemot_site::folder::{Folder, folder_address, folder_body, pack_folder};
use gemot_site::shared_link::open_shared;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let [seed, title, source, body, folder] =
        <[String; 5]>::try_from(std::env::args().skip(1).collect::<Vec<_>>())
            .map_err(|_| "usage: sign_test_clip SEED TITLE SOURCE BODY FOLDER")?;
    let key = SigningKey::from_bytes(&[seed.parse()?; 32]);
    let public = *key.verifying_key().as_bytes();
    let clip = ClipPayloadV1::new(&source, Some(&title), None, &body);
    let file = |path: &str, text: &str| {
        let media_type = "text/markdown".to_owned();
        (path.to_owned(), media_type, text.as_bytes().to_vec())
    };
    let shared = (source == "folder")
        .then(|| {
            Folder::new(
                &title,
                [file("index.md", &body), file("notes/more.md", "More.")],
            )
        })
        .transpose()?;
    let signed = match &shared {
        Some(folder) => folder_body(folder, "test", 1_797_000_000_000)?,
        None => clip_body(&clip, "test", 1_797_000_000_000)?,
    };
    let operation = EditionWriter::new(key).append(&signed)?;
    let operations = [operation];
    let id = verify_edition_chain(&public, &operations, EditionLimits::default())?
        .head()
        .id;
    let link = ClipLink {
        address: match shared {
            Some(_) => folder_address(public, id),
            None => clip_address(public, id),
        },
        page: None,
    };
    let file = match &shared {
        Some(folder) => pack_folder(&operations, folder)?,
        None => pack_clip(&operations, &clip.encode()?)?,
    };
    open_shared(&link.address, &file, None)?;
    std::fs::write(
        std::path::Path::new(&folder).join(link.file_name().ok_or("no edition")?),
        file,
    )?;
    println!("{link}");
    Ok(())
}
