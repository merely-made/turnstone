use super::*;

impl ChromeSurfaces {
    pub(crate) fn selector_point(&self, selector: &taproot::Selector) -> Option<(f32, f32)> {
        let root = self.runner.window_root(*self.projections.first()?)?;
        self.layouts
            .first()?
            .selector_point(&self.dom.borrow(), root, selector)
    }

    #[cfg(test)]
    pub fn new() -> Self {
        Self::for_project(crate::application::Application::stock().unwrap())
    }

    pub(crate) fn for_project(project: crate::application::Application) -> Self {
        let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
        let state = ChromeState {
            project,
            focus_cards: Vec::new(),
            connection: Default::default(),
            forme_fields: Default::default(),
            peek_selected: None,
            peek_below: None,
            map_detail: None,
            peek_forme: None,
            relation_targets: Vec::new(),
            menu: None,
            menu_selected: 0,
            history_rows: Vec::new(),
            documents_start: 0,
            relationships_start: 0,
            relationship_source: None,
            relationship_editor: Default::default(),
            editable_assertions: Vec::new(),
            layout: Default::default(),
            base_activity: None,
            activity_cue: None,
            territory: false,
            tools: Vec::new(),
            connections: Vec::new(),
            documents: Default::default(),
            page_count: 0,
            reading_stacks: Vec::new(),
            windows: vec![WindowChrome {
                primary: true,
                ..WindowChrome::default()
            }],
            open: false,
            inline_address: false,
            inline_anchor: None,
            pointer_card: None,
            omnibar_input: TextInput::default(),
            omnibar_selection: Vec::new(),
            rows: Vec::new(),
            omnibar_placement: ChromePlacement::Overlay,
            shellbar_placement: ChromePlacement::Docked(ChromeEdge::Right),
            shellbar_visible: true,
            zoom: 1.0,
            personal: Default::default(),
            available:Default::default(),
            hot_member:None,
            scope_controls: Default::default(),
            tab_history: [false; 2],
            scope_crumbs: Vec::new(),
            focused_node: None,
            focused_kept: false,
            page_media_action: None,
            fetching: false,
            fetch_status: None,
            address: None,
            trust: None,
            connection_report: Vec::new(),
            site_filtering: None,
            page_note: None,
            downloading: 0,
            link_preview: None,
            find: cambium::ReadFind::default(),
            decision: None,
            history_overlay: None,
        };
        let mut runner = GenetMultiRunner::new(state);
        let primary =
            runner.push_forest_projection(dom.clone(), Box::new(chrome_logic(0)) as ChromeLogic);
        Self {
            dom,
            runner,
            projections: vec![primary],
            layouts: vec![crate::ui::RetainedSubtreeLayout::new()],
            appearance: crate::shell_services::AppearanceConfig::default(),
            card_leaves: sprigging::LeafRegistry::new(),
            card_paint: sprigging::RenderedLeaves::default(),
            menu_opener: None,
            held_command:None,
            menu_origin:None,
            history_press: None,
            page_list: Default::default(),
            connection_keys: false,
            connection_ring: false,
            area: None,
            area_at: 0,
            focus_shown: false,
            downloading: Default::default(),
        }
    }

    pub fn ensure_slot(&mut self, slot: usize) {
        while self.projections.len() <= slot {
            let next = self.projections.len();
            let id = self.runner.push_forest_projection(
                self.dom.clone(),
                Box::new(chrome_logic(next)) as ChromeLogic,
            );
            self.projections.push(id);
            self.layouts.push(crate::ui::RetainedSubtreeLayout::new());
        }
    }

    #[cfg(test)]
    pub fn layout_rebuilds(&self, slot: usize) -> u32 {
        self.layouts.get(slot).map_or(0, |layout| layout.rebuilds())
    }

    #[cfg(test)]
    pub fn layout_starts(&self, slot: usize) -> u32 {
        self.layouts.get(slot).map_or(0, |layout| layout.starts())
    }

    pub(super) fn absorb_dom_mutations(&mut self) {
        let mut dom = self.dom.borrow_mut();
        for layout in &mut self.layouts {
            layout.note_changes(&dom);
        }
        dom.drain_mutations(&mut Vec::new());
    }
}
