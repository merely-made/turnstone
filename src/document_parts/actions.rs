use super::*;
use chirograph::document::{Index, Part};

/// Read just the selected subtree, never attributes, references, suggested
/// external resources or an alternate extraction of the same article.
pub fn selected_text(doc: &Reading, t: &Target) -> Result<String, String> {
    let idx = Index::new(doc)?;
    if !idx.contains(t) {
        return Err("Edition or selection changed".into());
    }
    let p = idx.part(&t.part).ok_or("Missing part")?;
    if let Some(text) = &p.text {
        return match t.selectors.as_slice() {
            [] => Ok(text.clone()),
            [s] => s
                .excerpt(text)
                .map(str::to_owned)
                .ok_or_else(|| "Selection changed".into()),
            _ => Err("Select one passage at a time".into()),
        };
    }
    if !t.selectors.is_empty() {
        return Err("Select text or use Crop".into());
    }
    let mut output = String::new();
    let has_dom = doc.parts.iter().any(|part| part.kind == "dom.document");
    let mut pending = vec![p];
    let mut seen = std::collections::BTreeSet::new();
    let mut separate = false;
    while let Some(part) = pending.pop() {
        if !seen.insert(&part.id)
            || part.kind == "dom.attribute"
            || (!p.kind.starts_with("fleece.") && part.kind.starts_with("fleece.") && has_dom)
        {
            continue;
        }
        if let Some(text) = &part.text {
            if (separate || part.kind != "dom.text")
                && !output.is_empty()
                && !output.ends_with('\n')
            {
                output.push('\n')
            }
            output.push_str(text);
            separate = false;
            continue;
        }
        separate |= matches!(
            part.kind.as_str(),
            "dom.p"
                | "dom.div"
                | "dom.li"
                | "dom.br"
                | "dom.tr"
                | "dom.h1"
                | "dom.h2"
                | "dom.h3"
                | "dom.h4"
                | "dom.h5"
                | "dom.h6"
        );
        pending.extend(
            idx.edges_from(&part.id)
                .iter()
                .rev()
                .filter(|e| e.kind == "contains" || (matches!(p.kind.as_str(),"table.column"|"table.merged") && e.kind=="includes"))
                .filter_map(|e| idx.part(&e.to)),
        );
    }
    if output.trim().is_empty() {
        return Err("No readable contents here. Select a child or use Crop.".into());
    }
    Ok(output)
}
fn href(p: &Part) -> Result<&str, String> {
    p.selectors
        .iter()
        .find_map(|s| match s {
            Selector::Native { scheme, value }
                if scheme == "inker.href"
                    || (scheme == "menu.target" && p.kind == "inker.menu-item")
                    || (scheme == "dom.href"
                        && matches!(p.kind.as_str(), "dom.a" | "dom.area" | "dom.link")) =>
            {
                Some(value.as_str())
            },
            _ => None,
        })
        .ok_or_else(|| "Select a hyperlink".to_owned())
}
pub fn link_address(doc: &Reading, t: &Target) -> Result<String, String> {
    let idx = Index::new(doc)?;
    if !idx.contains(t) {
        return Err("Source changed".into());
    }
    let address = href(idx.part(&t.part).ok_or("Missing link")?)?;
    if address.starts_with('#') {
        return Err("Fragment unavailable in this reading".into());
    }
    let url = url::Url::parse(address)
        .or_else(|_| url::Url::parse(&t.edition.resource)?.join(address))
        .map_err(|e| e.to_string())?;
    if matches!(
        url.scheme(),
        "javascript" | "vbscript" | "data" | "blob" | "file" | "about"
    ) || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Not a navigable document link".into());
    }
    Ok(url.into())
}

impl View {
    pub(super) fn open_link(&mut self, t: Target) -> Result<(), String> {
        let member = self.source(&t).ok_or("Expand the source")?;
        let map = self.maps.get(&member).ok_or("Missing document")?;
        let value = href(map.part(&t).ok_or("Missing link")?)?;
        if let Some(fragment) = value.strip_prefix('#') {
            let expected = format!("dom-id:{fragment}");
            let mut matches = map
                .reading()
                .parts
                .iter()
                .filter(|p| p.native_id.as_deref() == Some(&expected));
            let next = matches
                .next()
                .ok_or("Unresolved or ambiguous document fragment")?;
            if matches.next().is_some() {
                return Err("Several fragment targets".into());
            }
            let target = Target::part(&t.edition, &next.id);
            return self.reveal(member, &target);
        }
        link_address(map.reading(), &t)?;
        self.jobs.push(Job::OpenLink(t));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reading_a_link_never_opens_it_or_includes_private_attributes() {
        let html = r#"<p title="private">hello <a href="../other">reader</a>!</p><a href="javascript:example()">bad</a>"#;
        let reading = document_readers::Source {
            owner: "test",
            address: "https://example.invalid/x/page",
            media_type: "text/html",
            bytes: html.as_bytes(),
            body: html,
        }
        .read()
        .unwrap();
        let t = |p: &Part| Target::part(&reading.edition, &p.id);
        let paragraph = reading.parts.iter().find(|p| p.kind == "dom.p").unwrap();
        assert_eq!(
            selected_text(&reading, &t(paragraph)).unwrap(),
            "hello reader!"
        );
        let mut links = reading.parts.iter().filter(|p| p.kind == "dom.a");
        assert_eq!(
            link_address(&reading, &t(links.next().unwrap())).unwrap(),
            "https://example.invalid/other"
        );
        assert!(link_address(&reading, &t(links.next().unwrap())).is_err());
    }
}
