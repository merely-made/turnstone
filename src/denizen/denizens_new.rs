use super::*;

impl Denizens {
    pub fn new(root: [u8; 32]) -> Self {
        Self {
            authority: DelegationTable::new(root),
            ..Self::default()
        }
    }

    pub fn pending() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.residents.is_empty()
    }
}
