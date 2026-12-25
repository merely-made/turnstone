use std::collections::VecDeque;

use inker::{SurfaceFrame, SurfaceProducer, SurfaceSettings, WebSurface};

use super::*;
use crate::content::{ContentFacts, ContentLane};

const SITE: &str = "https://example.test";
const ENGINE: &str = "test.web";

#[derive(Default)]
struct Page {
    held: Vec<inker::Cookie>,
    reads: bool,
    asked: VecDeque<(WebRequestId, String)>,
}

type Done = Result<(), SurfaceError>;

impl SurfaceProducer for Page {
    fn resize(&mut self, _: u32, _: u32) -> Done {
        Ok(())
    }

    fn set_offset(&mut self, _: i32, _: i32) -> Done {
        Ok(())
    }

    fn acquire_frame(&mut self) -> Result<Option<SurfaceFrame>, SurfaceError> {
        Ok(None)
    }

    fn send_mouse_input(&mut self, _: inker::MouseEvent) -> Done {
        Ok(())
    }

    fn send_pointer_input(&mut self, _: inker::PointerEvent) -> Done {
        Ok(())
    }

    fn send_keyboard_input(&mut self, _: inker::KeyboardEvent) -> Done {
        Ok(())
    }

    fn move_focus(&mut self, _: inker::FocusReason) -> Done {
        Ok(())
    }

    fn poll_cursor_shape(&mut self) -> Option<inker::CursorShape> {
        None
    }

    fn apply_settings(&mut self, _: &SurfaceSettings) -> Done {
        Ok(())
    }

    fn as_web_surface(&mut self) -> Option<&mut dyn WebSurface> {
        Some(self)
    }
}

impl WebSurface for Page {
    fn navigate_to_url(&mut self, _: &str) -> Done {
        Ok(())
    }

    fn navigate_to_string(&mut self, _: &str) -> Done {
        Ok(())
    }

    fn reload(&mut self) -> Done {
        Ok(())
    }

    fn stop(&mut self) -> Done {
        Ok(())
    }

    fn go_back(&mut self) -> Done {
        Ok(())
    }

    fn go_forward(&mut self) -> Done {
        Ok(())
    }

    fn can_go_back(&self) -> bool {
        false
    }

    fn can_go_forward(&self) -> bool {
        false
    }

    fn set_cookie(&mut self, _: &inker::Cookie) -> Done {
        Ok(())
    }

    fn request_cookies_for_url(&mut self, id: WebRequestId, url: &str) -> Done {
        if !self.reads {
            return Err(SurfaceError::Unsupported("no cookies here".into()));
        }
        self.asked.push_back((id, url.to_owned()));
        Ok(())
    }

    fn delete_cookie(&mut self, cookie: &inker::Cookie) -> Done {
        self.held.retain(|held| held != cookie);
        Ok(())
    }

    fn poll_web_event(&mut self) -> Option<inker::WebSurfaceEvent> {
        None
    }
}

struct Pages(BTreeMap<Uuid, Page>);

impl NodeSurfaces for Pages {
    fn surface_mut(&mut self, page: &Uuid) -> Option<&mut dyn SurfaceProducer> {
        self.0.get_mut(page).map(|page| page as _)
    }

    fn has_surface(&self, page: &Uuid) -> bool {
        self.0.contains_key(page)
    }

    fn has_document(&self, _: &Uuid) -> bool {
        false
    }

    fn surfaces_mut(&mut self) -> impl Iterator<Item = (Uuid, &mut dyn SurfaceProducer)> {
        self.0.iter_mut().map(|(id, page)| (*id, page as _))
    }

    fn surface_count(&self) -> usize {
        self.0.len()
    }
}

fn cookie(name: &str) -> inker::Cookie {
    inker::Cookie {
        name: name.into(),
        value: "a secret".into(),
        domain: ".example.test".into(),
        path: "/".into(),
        ..Default::default()
    }
}

struct Bench {
    hosted: HostedCookies,
    pages: Pages,
    content: ContentStates,
}

impl Bench {
    fn new(reads: bool, pages: usize) -> Self {
        let mut content = ContentStates::default();
        let pages = (1..=pages as u128).map(Uuid::from_u128).map(|id| {
            let facts = ContentFacts {
                engine: ENGINE.into(),
                lane: ContentLane::Surface,
                structure: None,
                lineage: None,
                capabilities: Default::default(),
            };
            content.note_live(id, Some(facts));
            let held = vec![cookie("sid"), cookie("theme")];
            let asked = VecDeque::new();
            (id, Page { held, reads, asked })
        });
        Self {
            pages: Pages(pages.collect()),
            hosted: HostedCookies::default(),
            content,
        }
    }

    fn ask(&mut self, forget: bool) {
        self.hosted
            .ask(&mut self.pages, &self.content, SITE, forget);
    }

    fn asked(&self) -> usize {
        self.pages.0.values().map(|page| page.asked.len()).sum()
    }

    fn answer(&mut self) {
        let waiting = self.pages.0.iter_mut();
        let waiting = waiting.filter_map(|(id, page)| {
            let (request, url) = page.asked.pop_front()?;
            assert_eq!(url, "https://example.test/");
            Some((*id, request, page.held.clone()))
        });
        for (page, request, held) in waiting.collect::<Vec<_>>() {
            self.hosted
                .arrived(&mut self.pages, page, request, Ok(held));
        }
    }

    fn cookies(&self) -> Vec<Cookie> {
        match self.hosted.answer(ENGINE) {
            Answer::Cookies(held) => held,
            other => panic!("the engine answered, not {other:?}"),
        }
    }
}

#[test]
fn an_engine_is_asked_once_through_one_of_its_pages() {
    let mut bench = Bench::new(true, 2);
    assert_eq!(bench.hosted.answer(ENGINE), Answer::Closed);
    bench.ask(false);
    bench.ask(false);
    assert_eq!(bench.asked(), 1);
    assert_eq!(bench.hosted.answer(ENGINE), Answer::Asked);
    bench.answer();
    let cookies = bench.cookies();
    let names: Vec<_> = cookies.iter().map(|held| held.id.name.as_str()).collect();
    assert_eq!(names, ["sid", "theme"]);
    assert_eq!(cookies[0].id.domain, "example.test");
    assert!(
        cookies
            .iter()
            .all(|held| held.engine.as_deref() == Some(ENGINE))
    );
    assert!(!format!("{cookies:?}").contains("secret"));
    bench.ask(false);
    assert_eq!(bench.asked(), 0);
    bench.hosted.start_over();
    bench.ask(false);
    assert_eq!(bench.asked(), 1);
}

#[test]
fn an_engine_that_cannot_list_cookies_says_why() {
    let mut bench = Bench::new(false, 1);
    bench.ask(false);
    let Answer::Refused(why) = bench.hosted.answer(ENGINE) else {
        panic!("the engine refused");
    };
    assert!(why.contains("no cookies here"), "{why}");
}

#[test]
fn one_cookie_leaves_and_the_engine_is_asked_again() {
    let mut bench = Bench::new(true, 1);
    bench.ask(false);
    bench.answer();
    let gone = bench.cookies().remove(0).id;
    let Bench {
        hosted,
        pages,
        content,
    } = &mut bench;
    hosted.remove(pages, content, ENGINE, &gone).unwrap();
    bench.ask(false);
    bench.answer();
    let left = bench.cookies();
    assert_eq!((left.len(), left[0].id.name.as_str()), (1, "theme"));
}

#[test]
fn a_forgotten_site_s_cookies_leave_the_engine_without_being_shown() {
    let mut bench = Bench::new(true, 1);
    bench.ask(true);
    assert_eq!(bench.hosted.answer(ENGINE), Answer::Closed);
    bench.answer();
    assert!(bench.pages.0.values().all(|page| page.held.is_empty()));
    assert_eq!(bench.hosted.answer(ENGINE), Answer::Closed);
}
