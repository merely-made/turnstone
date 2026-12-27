use super::*;

impl DocumentPanel {
    /// Applying an admitted arrangement is a local view choice. A label or a
    /// relative position received from a collaborator never moves the camera.
    pub fn place(&mut self, entry: &parts::Association) -> Result<(), String> {
        let Relation::Arrangement(positions) = &entry.kind else {
            return Err("Expected an arrangement".into());
        };
        if positions.len() != entry.anchors.len()
            || !positions.iter().flatten().all(|v| (0..=100).contains(v))
        {
            return Err("Expected positions in percent".into());
        }
        for (a, [x, y]) in entry.anchors.iter().zip(positions) {
            let key = node(a.key, &a.target.part);
            self.positions
                .insert(key, (entry.id, (*x as f32 / 100.0, *y as f32 / 100.0)));
        }
        self.redraw_local();
        Ok(())
    }
    pub fn placed(&self, id: uuid::Uuid) -> bool {
        self.positions.values().any(|(a, _)| *a == id)
    }
    pub fn unplace(&mut self, id: uuid::Uuid) {
        self.positions.retain(|_, (a, _)| *a != id);
        self.redraw_local();
    }
    pub fn placements(&self) -> HashMap<String, (f32, f32)> {
        self.positions
            .iter()
            .map(|(k, (_, p))| (k.clone(), *p))
            .collect()
    }
}
