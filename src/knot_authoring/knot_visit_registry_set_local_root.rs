use super::*;

impl KnotVisitRegistry {
    pub(crate) fn set_local_root(&mut self, root: Option<[u8; 32]>) {
        self.local_root = root;
    }

    pub(crate) fn is_local(&self, root: &[u8; 32]) -> bool {
        self.local_root.as_ref() == Some(root)
    }

    pub(crate) fn holder(&self, root: &[u8; 32]) -> Option<Arc<KnotHub>> {
        self.holders.get(root).cloned()
    }

    pub(crate) fn insert_holder(&mut self, root: [u8; 32], hub: Arc<KnotHub>) {
        self.holders.insert(root, hub);
    }

    pub(crate) fn clear(&mut self) {
        self.notebooks.clear();
        self.holders.clear();
        self.local_root = None;
    }
}
