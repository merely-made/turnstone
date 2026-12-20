use super::*;

impl KnotRuntimeWitness {
    pub fn matches_save_token(&self, candidate: &[u8]) -> bool {
        self.base_token == candidate
    }
}
