// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::shell_services::{AppearanceConfig, DocumentPalettes, ThemeMode};
use genet_documents::LiveryDocumentSession;
use genet_livery::{ColorScheme, NormalScheme};
use mere_document_lanes::{SmolwebDocumentSession, SmolwebTheme};
use tabard::theme::registry::*;

fn appearance(id: &str, mode: Mode) -> AppearanceConfig {
    let choice = tabard::resolve_theme_choice(
        &ThemeRegistry::default(),
        &tabard::theme::choice::ThemeChoice::new(id, Some(mode.clone())),
    )
    .unwrap();
    AppearanceConfig {
        theme_mode: ThemeMode::from_setting(Some(&mode.as_key())),
        document_palettes: Arc::new(DocumentPalettes::resolve(Some(&choice))),
        ..Default::default()
    }
}

struct Tile {
    contents: NodeDocuments,
    engines: Arc<inker::SessionRegistry<Scene>>,
    surfaces: Arc<inker::SurfaceEngineRegistry>,
    epoch: std::time::Instant,
    surface: Surface,
}

impl Tile {
    fn new(address: &str, mime: &str, body: &str, pin: Option<&str>) -> Self {
        let engines = Arc::new(super::super::super::standard_content_engines());
        let surfaces = Arc::new(inker::SurfaceEngineRegistry::new());
        let epoch = std::time::Instant::now();
        let request = inker::SessionSpawnRequest::new(address)
            .with_body(body.to_owned())
            .with_content_type(mime)
            .with_viewport(400, 300);
        let decision =
            super::super::super::standard_route_policy().route(&inker::EngineRouteRequest {
                workspace_id: inker::WorkspaceRouteId::new("paper"),
                view: None,
                node: None,
                address: address.into(),
                content_type: request.content_type.clone(),
                pinned_engine: pin.map(str::to_owned),
            });
        let controller = PeltController::new_shared(
            engines.clone(),
            surfaces.clone(),
            PeltControllerConfig::from_request(decision.engine_id.clone(), request)
                .with_host_history(),
            super::super::super::ShellClock(epoch),
        )
        .unwrap();
        if let Some(page) = controller
            .session()
            .as_any_ref()
            .downcast_ref::<LiveryDocumentSession>()
        {
            assert_eq!(
                page.document().generation(),
                0,
                "spawn precedes first paint"
            );
        }
        let node = uuid::Uuid::from_u128(9);
        let mut contents = NodeDocuments::default();
        contents.insert(
            node,
            PeltContent::from_controller(
                controller,
                PeltRoute {
                    decision,
                    source: PeltRouteSource::Automatic,
                    state: PeltRouteState::Document,
                },
            ),
        );
        Self {
            contents,
            engines,
            surfaces,
            epoch,
            surface: Surface {
                id: SurfaceId(4),
                kind: SurfaceKind::Content(node),
                rect: Rect::new(0., 0., 400., 300.),
            },
        }
    }

    fn place(&mut self, appearance: &AppearanceConfig) {
        let mut host = HostPlacement::at(self.surface, 0, true, 1.);
        host.color_mode = appearance.tabard_mode().profile();
        host.colors = PlacementColors::for_appearance(appearance);
        self.contents.sync_placements(
            vec![host],
            self.engines.clone(),
            self.surfaces.clone(),
            self.epoch,
        );
    }

    fn session<T: 'static>(&self) -> &T {
        let pool = &self.contents.pool;
        let key = pool.placement(&self.surface.id).unwrap().content;
        pool.content(&key)
            .unwrap()
            .document()
            .unwrap()
            .session()
            .as_any_ref()
            .downcast_ref::<T>()
            .unwrap()
    }

    fn draw(&mut self) -> Srgb {
        let Some(pelt_core::PeltLayer::Document(frame)) =
            self.contents.pool.try_frame(&self.surface.id).unwrap()
        else {
            panic!("expected a document frame")
        };
        frame
            .ops
            .iter()
            .find_map(|op| {
                let netrender::SceneOp::Rect(rect) = op else {
                    return None;
                };
                if rect.x1 - rect.x0 < 399. || rect.y1 - rect.y0 < 299. {
                    return None;
                }
                let [r, g, b, a] = rect.color.map(|c| (c * 255.).round() as u8);
                Some(Srgb::rgba(r, g, b, a))
            })
            .expect("viewport paper in the first returned scene")
    }
}

#[test]
fn livery_gets_both_schemes_before_first_paint_and_follows_independent_changes() {
    let mut tile = Tile::new(
        "https://example.test/",
        "text/html",
        "<body>Hello</body>",
        None,
    );
    let mut host = appearance(THEME_ID_MERELY, Mode::Dark);
    tile.place(&host);
    let page = tile.session::<LiveryDocumentSession>();
    assert_eq!(page.normal_scheme(), NormalScheme::Light);
    assert_eq!(page.preferred_color_scheme(), ColorScheme::Dark);
    let defaults = page.page_defaults().unwrap();
    let p = host.document_palettes.dark.paper_ink().paper;
    assert_eq!(defaults.dark.paper.to_srgb8(), Some((p.r, p.g, p.b, p.a)));
    assert_ne!(defaults.light, defaults.dark);
    // Pelt prepares input for the focused placement by drawing once. This
    // happens inside set_placements, after sync_appearance, not at spawn.
    assert!(page.document().has_current_frame());
    assert_eq!(page.document().generation(), 1);
    assert_eq!(tile.draw(), p);
    assert_eq!(
        tile.session::<LiveryDocumentSession>()
            .document()
            .generation(),
        1
    );
    assert!(tile.session::<LiveryDocumentSession>().page_is_unstyled());
    let key = tile
        .contents
        .pool
        .placement(&tile.surface.id)
        .unwrap()
        .content;
    let revision = tile.contents.pool.paint_revision(&key);
    tile.place(&host);
    assert_eq!(tile.contents.pool.paint_revision(&key), revision);
    host.theme_mode = ThemeMode::Light;
    tile.place(&host);
    assert_eq!(
        tile.session::<LiveryDocumentSession>()
            .preferred_color_scheme(),
        ColorScheme::Light
    );
    assert_eq!(tile.draw(), host.document_palettes.light.paper_ink().paper);
    host = appearance(THEME_ID_DEFAULT, Mode::HcDark);
    tile.place(&host);
    assert_ne!(
        tile.session::<LiveryDocumentSession>().page_defaults(),
        Some(defaults)
    );
    assert_eq!(tile.draw(), host.document_palettes.dark.paper_ink().paper);
    host.page_colors = false;
    tile.place(&host);
    let page = tile.session::<LiveryDocumentSession>();
    assert_eq!(page.page_defaults(), None);
    assert_eq!(page.preferred_color_scheme(), ColorScheme::Dark);
    assert_eq!(tile.draw(), Srgb::WHITE);
}

#[test]
fn author_colours_exclude_paper_and_a_scheme_list_does_not() {
    let host = appearance(THEME_ID_MERELY, Mode::Dark);
    for (style, expected) in [
        ("body { background: #f4efe3; }", Srgb::rgb(244, 239, 227)),
        (
            "html { color-scheme: light dark; }",
            host.document_palettes.dark.paper_ink().paper,
        ),
        (
            "html { color-scheme: light; }",
            host.document_palettes.light.paper_ink().paper,
        ),
    ] {
        let mut tile = Tile::new(
            "https://example.test/",
            "text/html",
            &format!("<style>{style}</style><body>Hello</body>"),
            None,
        );
        tile.place(&host);
        assert_eq!(tile.draw(), expected);
    }
}

#[test]
fn readers_use_all_five_colours_or_warm_independently_of_pages() {
    let html = format!(
        "<main><h1>Title</h1>{}</main>",
        "<p>Long enough to extract a paragraph for the retained Reader appearance.</p>".repeat(20)
    );
    let mut tile = Tile::new(
        "https://example.test/",
        "text/html",
        &html,
        Some(inker::routing::ENGINE_GENET_READER),
    );
    for mode in [Mode::Dark, Mode::Light, Mode::HcDark, Mode::HcLight] {
        let mut host = appearance(THEME_ID_MERELY, mode.clone());
        host.page_colors = false;
        tile.place(&host);
        let palette = if mode.dark() {
            &host.document_palettes.dark
        } else {
            &host.document_palettes.light
        };
        let expected = palette.reader_palette();
        let Some(SmolwebTheme::App(actual)) = tile
            .session::<mere_document_lanes::ReaderDocumentSession>()
            .theme()
        else {
            panic!("missing Reader palette")
        };
        assert_eq!(
            (
                &actual.bg,
                &actual.fg,
                &actual.link,
                &actual.quote,
                &actual.pre_bg
            ),
            (
                &expected.bg,
                &expected.fg,
                &expected.link,
                &expected.quote,
                &expected.pre_bg
            )
        );
        assert_eq!(tile.draw(), palette.paper_ink().paper);
        host.page_colors = true;
        tile.place(&host);
        assert_eq!(tile.draw(), palette.paper_ink().paper);
        if mode.dark() {
            host.theme_mode = if mode.high_contrast() {
                ThemeMode::HcLight
            } else {
                ThemeMode::Light
            };
            tile.place(&host);
            assert_eq!(tile.draw(), host.document_palettes.light.paper_ink().paper);
            host.theme_mode = ThemeMode::from_setting(Some(&mode.as_key()));
        }
        host.reader_colors = pandect::ReaderColors::Warm;
        tile.place(&host);
        assert_eq!(
            tile.session::<mere_document_lanes::ReaderDocumentSession>()
                .theme(),
            Some(&SmolwebTheme::System)
        );
        let warm = if mode.dark() {
            Srgb::rgb(22, 24, 28)
        } else {
            Srgb::rgb(251, 250, 247)
        };
        assert_eq!(tile.draw(), warm);
    }
}

#[test]
fn file_navigation_supplies_the_missing_type_only_for_local_pages() {
    use crate::shell::gestures::local_page_mime;
    let root = tempfile::tempdir().unwrap();
    for (file, mime) in [
        ("notes.TXT", Some("text/plain")),
        ("my page.html", Some("text/html")),
        ("index.htm", Some("text/html")),
        ("unknown", None),
    ] {
        let url = url::Url::from_file_path(root.path().join(file)).unwrap();
        assert_eq!(local_page_mime(url.as_str()), mime);
    }
    assert_eq!(local_page_mime("https://example.test/path.txt"), None);
}

#[test]
fn plain_text_follows_pages_while_capsules_keep_site_colours() {
    for (address, mime, standalone) in [
        ("file:///sample.txt", "text/plain", true),
        (
            "https://example.test/sample.txt",
            "text/plain; charset=utf-8",
            true,
        ),
        ("gemini://example.test/", "text/gemini", false),
        ("gemini://example.test/sample.txt", "text/plain", false),
        ("gopher://example.test/0sample", "text/plain", false),
    ] {
        let mut tile = Tile::new(address, mime, "Literal text", None);
        let mut host = appearance(THEME_ID_MERELY, Mode::Dark);
        host.reader_colors = pandect::ReaderColors::Warm;
        for enabled in [true, false] {
            host.page_colors = enabled;
            tile.place(&host);
            let doc = tile.session::<SmolwebDocumentSession>().document();
            if standalone {
                let Some(SmolwebTheme::App(p)) = doc.theme() else {
                    panic!("{address}")
                };
                let expected = host.document_palettes.dark.reader_palette();
                assert_eq!(p.bg, if enabled { &expected.bg } else { "#ffffff" });
                assert_eq!(p.fg, if enabled { &expected.fg } else { "#000000" });
            } else {
                assert_eq!(doc.theme(), Some(&SmolwebTheme::Site));
            }
            tile.draw();
        }
    }
}

#[test]
fn ordinary_and_visited_links_pass_on_paper_and_active_stays_genets_colour() {
    use livery::values::SystemColor::{ActiveText, LinkText, VisitedText};
    let registry = ThemeRegistry::default();
    let system = livery::media::SystemPalette::default();
    for id in [
        THEME_ID_DEFAULT,
        THEME_ID_LIGHT,
        THEME_ID_DARK,
        THEME_ID_HIGH_CONTRAST,
        THEME_ID_MERELY,
        THEME_ID_GRAPHSHELL_NIGHT,
    ] {
        for mode in [Mode::Light, Mode::Dark, Mode::HcLight, Mode::HcDark] {
            let paper = registry
                .theme_def(id)
                .unwrap()
                .palette_for_mode(&mode)
                .unwrap()
                .paper_ink()
                .paper;
            let scheme = if mode.dark() {
                ColorScheme::Dark
            } else {
                ColorScheme::Light
            };
            let color = |role| {
                let (r, g, b, a) = system.get(scheme, role).to_srgb8().unwrap();
                Srgb::rgba(r, g, b, a)
            };
            for role in [LinkText, VisitedText] {
                assert!(
                    tinct::contrast(color(role), paper) >= 4.5,
                    "{id} {mode:?} {role:?}"
                );
            }
            let channel = if mode.dark() { 112 } else { 0 };
            assert_eq!(color(ActiveText), Srgb::rgb(255, channel, channel));
        }
    }
}
