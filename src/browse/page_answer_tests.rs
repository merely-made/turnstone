use super::*;

#[test]
fn a_server_error_page_answers_a_page_and_its_source_but_not_a_feed() {
    let node = Uuid::new_v4();
    let url = "https://example.test/gone";
    let mut pending = PendingFetches::default();
    pending.note_page(60, url, node, url, false);
    pending.note_source(61, url, node, false);
    pending.note_feed(62, url, node, false);
    let mut answer = |request| {
        update_from_fetch(
            FetchUpdate::ErrorPage(fetch::ErrorPage {
                request,
                url: url.into(),
                status: 410,
                page: fetch::Fetched::text(Some("text/html".into()), "<p>gone</p>"),
            }),
            &mut pending,
        )
    };
    match (answer(60), answer(61), answer(62), answer(63)) {
        (
            Some(Update::PageFetched { result: Ok(page), .. }),
            Some(Update::PageSourceFetched { result: Ok(source), .. }),
            Some(Update::FeedFetched { result: Err(feed), .. }),
            None,
        ) => {
            assert_eq!((page.status, source.status), (Some(410), Some(410)));
            assert_eq!(page.body, "<p>gone</p>");
            assert_eq!(feed, "HTTP 410");
        },
        _ => panic!("an error page reached the wrong requester"),
    }
}

#[test]
fn a_small_web_page_is_named_by_its_first_heading() {
    let url = "gemini://capsule.test/notes/";
    let answered = |media: &str, body: &str, status| {
        let mut canvas = Canvas::new();
        let key = canvas.visit(url);
        let node = canvas.graph().get_node(key).unwrap().id;
        let mut page = FetchedPage::text(Some(media.to_owned()), body);
        page.status = status;
        apply_page(&mut canvas, node, url.to_owned(), Ok(page));
        canvas.graph().get_node(key).unwrap().title.clone()
    };
    let gemtext = "Hello\n## Part\n# Field notes\n# Later";
    assert_eq!(answered("text/gemini; lang=en", gemtext, None), "Field notes");
    assert_eq!(answered("text/markdown", "# A *short* list", None), "A short list");
    assert_eq!(answered("text/plain", "# Not a heading", None), url);
    assert_eq!(answered("text/gemini", "No heading here", None), url);
    assert_eq!(answered("text/gemini", "# Not found", Some(404)), url);
    let long = format!("{}\n# Too far down", "é".repeat(40_000));
    assert_eq!(answered("text/gemini", &long, None), url);
}
