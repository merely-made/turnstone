use super::*;

impl PermissionRegistry {
    pub(crate) fn all(
        &self,
    ) -> impl Iterator<Item = (&str, &PermissionDescriptor, PermissionState)> {
        let remembered = self.remembered.iter();
        remembered.map(|(key, state)| (key.origin.as_str(), &key.descriptor, *state))
    }

    fn set(
        &mut self,
        origin: &str,
        descriptor: &PermissionDescriptor,
        state: PermissionState,
    ) -> Result<(), PolicyError> {
        let key = PermissionKey {
            origin: canonical_origin(origin),
            descriptor: descriptor.clone(),
        };
        match state {
            PermissionState::Prompt => drop(self.remembered.remove(&key)),
            answer => drop(self.remembered.insert(key, answer)),
        }
        self.save()
    }

    fn forget(&mut self, origin: &str) -> Result<(), PolicyError> {
        let origin = canonical_origin(origin);
        let before = self.remembered.len();
        self.remembered.retain(|key, _| key.origin != origin);
        if self.remembered.len() == before {
            return Ok(());
        }
        self.save()
    }
}

impl CredentialProvider {
    fn forget(&mut self, origin: &str) {
        let Ok(url) = url::Url::parse(origin) else {
            return;
        };
        let (host, port) = (url.host_str(), url.port_or_known_default());
        self.credentials.retain(|space, _| {
            space.is_proxy == Some(true)
                || (Some(space.host.as_str()), Some(space.port)) != (host, port)
        });
    }
}

impl WebPolicyService {
    pub(crate) fn set_permission(
        &mut self,
        origin: &str,
        permission: &PermissionDescriptor,
        state: PermissionState,
    ) -> Result<(), PolicyError> {
        self.registry.set(origin, permission, state)
    }

    pub(crate) fn forget_site(&mut self, origin: &str) -> Result<(), PolicyError> {
        self.credentials.forget(origin);
        self.registry.forget(origin)
    }
}
