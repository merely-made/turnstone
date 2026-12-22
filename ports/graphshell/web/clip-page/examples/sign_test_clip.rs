use gemot_site::clip::{ClipPayloadV1, clip_address, clip_body};
use gemot_site::clip_file::{ClipLink, open_clip_file, pack_clip};
use gemot_site::editions::{EditionLimits, EditionWriter, SigningKey, verify_edition_chain};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let [seed, title, source, body, folder] =
        <[String; 5]>::try_from(std::env::args().skip(1).collect::<Vec<_>>())
            .map_err(|_| "usage: sign_test_clip SEED TITLE SOURCE BODY FOLDER")?;
    let key = SigningKey::from_bytes(&[seed.parse()?; 32]);
    let public = *key.verifying_key().as_bytes();
    let clip = ClipPayloadV1::new(&source, Some(&title), None, &body);
    let operation =
        EditionWriter::new(key).append(&clip_body(&clip, "test", 1_797_000_000_000)?)?;
    let operations = [operation];
    let id = verify_edition_chain(&public, &operations, EditionLimits::default())?
        .head()
        .id;
    let link = ClipLink {
        address: clip_address(public, id),
        page: None,
    };
    let file = pack_clip(&operations, &clip.encode()?)?;
    open_clip_file(&link.address, &file, None)?;
    std::fs::write(
        std::path::Path::new(&folder).join(link.file_name().ok_or("no edition")?),
        file,
    )?;
    println!("{link}");
    Ok(())
}
