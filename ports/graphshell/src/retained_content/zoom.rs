//! Reflow in document units before scaling the page scene, never the shell.
//! The content slot is one showing. Replacing the session retires its scale.
use super::*;
impl ContentSlot {
    pub fn page_zoom(&self) -> f32 {
        self.page_zoom
    }

    pub fn requested_zoom_percent(&self) -> u16 {
        self.requested_zoom
    }

    /// Reapply a saved request without substituting the engine's clamp
    /// for the user's preference.
    /// # Errors
    /// Zero and retired or hidden sessions cannot supply a scale.
    pub fn restore_zoom_percent(&mut self, percent: u16) -> Result<(), String> {
        if percent == 0 {
            return Err("Invalid zoom request".into());
        }
        self.set_page_zoom(f32::from(percent.clamp(25, 500)) / 100.)?;
        self.requested_zoom = percent;
        Ok(())
    }

    /// Preserve the reading position while changing the document viewport.
    /// # Errors
    /// Hidden or retired sessions and scales outside 25% through 500% are refused.
    pub fn set_page_zoom(&mut self, scale: f32) -> Result<(), String> {
        if !self.visible || self.session_identity().is_none() || !(0.25..=5.).contains(&scale) {
            return Err("No zoomable page in this showing".into());
        }
        self.requested_zoom = (scale * 100.).round() as u16;
        if self.page_zoom != scale {
            let anchor = self.reading_anchor();
            self.page_zoom = scale;
            self.revision = self.revision.wrapping_add(1);
            if let Some(anchor) = anchor {
                self.restore_reading_anchor(anchor);
            }
        }
        Ok(())
    }
    pub(super) fn document_input(&self, mut event: SessionInput) -> SessionInput {
        match &mut event {
            SessionInput::PointerButton { x, y, .. } | SessionInput::PointerMoved { x, y, .. } => {
                *x /= self.page_zoom;
                *y /= self.page_zoom;
            },
            _ => {},
        }
        event
    }
    pub(super) fn zoomed_scene(&self, mut scene: Scene, width: f32, height: f32) -> Scene {
        let z = self.page_zoom;
        if z != 1. {
            let scale = netrender::Transform::scale_2d(z, z);
            // Netrender reserves index zero for identity when a producer
            // scene is installed as a fragment. Scale the users of zero,
            // never the sentinel (including when every op used identity).
            for t in scene.transforms.iter_mut().skip(1) {
                *t = t.then(&scale);
            }
            let root = scene.push_transform(scale);
            for op in &mut scene.ops {
                use netrender::SceneOp::*;
                let id = match op {
                    Rect(r) => &mut r.transform_id,
                    Stroke(s) => &mut s.transform_id,
                    Gradient(g) => &mut g.transform_id,
                    Image(i) => &mut i.transform_id,
                    Pattern(p) => &mut p.transform_id,
                    Shape(s) => &mut s.transform_id,
                    GlyphRun(r) => &mut r.transform_id,
                    PushLayer(l) => &mut l.transform_id,
                    PopLayer => continue,
                    Fragment(f) => &mut f.transform_id,
                    BoxShadow(b) => &mut b.transform_id,
                };
                if *id == 0 {
                    *id = root;
                }
            }
            scene.viewport_width = width.max(1.).round() as u32;
            scene.viewport_height = height.max(1.).round() as u32;
        }
        scene
    }
}

#[test]
fn page_zoom_is_per_showing_and_preserves_fragment_identity() {
    let mut host = ContentHost::default();
    let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
    let source = HeldContent::text("mere://saved/a", "Held A", "A long paragraph. ".repeat(80));
    let one = host.open(a, source.clone()).unwrap();
    let two = host.open(b, source).unwrap();
    host.show_only(&[a, b]);
    {
        let mut slot = one.borrow_mut();
        slot.frame(500., 320., 1.).unwrap();
        let identity = slot.session_identity().unwrap().instance_id;
        slot.restore_zoom_percent(1200).unwrap();
        assert_eq!(slot.requested_zoom_percent(), 1200);
        assert_eq!(slot.page_zoom(), 5.);
        assert!(slot.restore_zoom_percent(0).is_err());
        assert_eq!(slot.requested_zoom_percent(), 1200);
        slot.set_page_zoom(5.).unwrap();
        assert_eq!(slot.requested_zoom_percent(), 500);
        slot.set_page_zoom(2.).unwrap();
        let revision = slot.revision;
        slot.set_page_zoom(2.).unwrap();
        assert_eq!(revision, slot.revision);
        assert!(slot.set_page_zoom(f32::NAN).is_err());
        let scene = slot.frame(500., 320., 2.).unwrap();
        assert_eq!(identity, slot.session_identity().unwrap().instance_id);
        assert_eq!((scene.viewport_width, scene.viewport_height), (500, 320));
        assert_eq!(scene.transforms[0].m, netrender::Transform::IDENTITY.m);
        assert!(
            scene
                .ops
                .iter()
                .any(|op| matches!(op,netrender::SceneOp::GlyphRun(run)
            if scene.transforms[run.transform_id as usize].m[0]==2.))
        );
    }
    assert_eq!(two.borrow().page_zoom(), 1.);
    host.show_only(&[b]);
    assert!(one.borrow_mut().set_page_zoom(1.).is_err());
    host.show_only(&[a]);
    assert_eq!(one.borrow().page_zoom(), 2.);
}
