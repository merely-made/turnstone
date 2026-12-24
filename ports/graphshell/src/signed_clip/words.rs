use super::*;
use gemot_site::clip::ClipPayloadV1;

const MAX_WORDS_BYTES: usize = 128 * 1024;
const MARKS: &str = "\\`*_[]<>~|$&!";

/// Words the person picked on a web page.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub id: String,
    pub url: String,
    pub title: String,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signed {
    address: String,
    file: String,
}

fn literal(line: &str) -> String {
    let mut text = String::with_capacity(line.len());
    let numbered = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let mark = if numbered.len() < line.len() && numbered.starts_with(['.', ')']) {
        line.len() - numbered.len()
    } else if line.starts_with(['#', '+', '-', '=', ':']) {
        0
    } else {
        line.len()
    };
    for (at, c) in line.char_indices() {
        if at == mark || MARKS.contains(c) {
            text.push('\\');
        }
        text.push(c);
    }
    text
}

impl Words {
    /// The unsigned clip. Marks in the words stay marks, so they cannot add links or pictures.
    pub fn clip(&self) -> Result<ClipPayloadV1, String> {
        let url = Url::parse(&self.url).map_err(|error| error.to_string())?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err("Only words from a web page can be signed here".into());
        }
        if self.text.len() > MAX_WORDS_BYTES {
            return Err("That is too much text for one clip. Pick fewer words".into());
        }
        let lines = self.text.lines().map(str::trim);
        let mut body: String = lines
            .filter(|line| !line.is_empty())
            .map(|line| format!("{}\n\n", literal(line)))
            .collect();
        if body.is_empty() {
            return Err("There are no words to sign".into());
        }
        body.push_str(&format!("[Source](<{url}>)\n"));
        let title = Some(self.title.trim()).filter(|title| !title.is_empty());
        Ok(ClipPayloadV1::new(url.as_str(), title, None, &body))
    }
}

/// Checks that this computer signed what it was asked to, and nothing else.
pub fn signed_here(
    asked: &ClipPayloadV1,
    answer: &[u8],
    page: Option<String>,
) -> Result<ClipRead, String> {
    let signed: Signed = serde_json::from_slice(answer).map_err(|error| error.to_string())?;
    let address = ClipLink::parse(&signed.address)
        .ok_or("this computer sent a damaged address")?
        .address;
    let file = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(&signed.file)
        .map_err(|_| "this computer sent a damaged clip")?;
    let opened = open_shared(&address, &file, None).map_err(|error| error.to_string())?;
    let same = opened.source_url.as_ref() == Some(&asked.source_url)
        && opened.title == asked.title
        && opened.selector == asked.selector
        && opened.markdown == asked.knot_body;
    if !same {
        return Err("this computer signed something else".into());
    }
    Ok(ClipRead {
        link: ClipLink { address, page },
        file,
        from: ClipSource {
            name: crate::smolweb::THIS_DEVICE.into(),
            url: String::new(),
        },
        skipped: Vec::new(),
        key: None,
    })
}

/// The name and bytes to put on a site, so the clip's link opens there.
pub async fn kept_file<B: Backend>(
    store: &B,
    text: &str,
) -> Result<(String, Vec<u8>), CaptureError> {
    let link = ClipLink::parse(text).ok_or_else(|| invalid("that is not a clip address"))?;
    let name = link
        .file_name()
        .ok_or_else(|| invalid("the address names no edition"))?;
    let bytes = store
        .get(&record_key(&link)?)
        .await
        .map_err(store_error)?
        .ok_or_else(|| invalid("the file is not kept here"))?;
    let record: KeptClip = serde_json::from_slice(&bytes).map_err(invalid)?;
    let file = STANDARD.decode(&record.file).map_err(invalid)?;
    Ok((name, file))
}

/// What Djinn needs to leave one kept clip with the person's other computers.
pub fn to_keep(address: &str, file: &[u8]) -> String {
    let file = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(file);
    serde_json::json!({ "address": address, "file": file }).to_string()
}

pub fn kept_on(answer: &[u8]) -> Result<String, String> {
    let names: Vec<String> = serde_json::from_slice(answer)
        .map_err(|_| "this computer sent an answer this browser does not know")?;
    let names = match names.split_last() {
        None => return Err("none of them took it".into()),
        Some((only, [])) => only.clone(),
        Some((last, others)) => format!("{} and {last}", others.join(", ")),
    };
    Ok(format!(
        "Kept on {names} · Your paired computers can open this clip's link from there"
    ))
}
