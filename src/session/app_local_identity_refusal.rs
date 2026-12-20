use super::*;

pub fn app_local_identity_refusal(data_root: &Path) -> Option<String> {
    [
        sporran::wallet_store::IDENTITY_DIR,
        sporran::PERSONAS_DIR,
    ]
    .into_iter()
    .map(|dir| data_root.join(dir))
    .find(|dir| dir.is_dir())
    .map(|dir| {
        crate::old_form::refusal(
            &dir,
            "an identity in Turnstone's own root, before the family-shared root",
        )
    })
}
