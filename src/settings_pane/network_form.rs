use cambium::TextInput;
use pandect::{FixedProxySettings, NetworkSettings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fields {
    Proxy,
    Script,
    Services,
}

#[derive(Default)]
pub(super) struct NetworkForm {
    pub open: Option<Fields>,
    pub address: TextInput,
    pub for_https: TextInput,
    pub except: TextInput,
    pub script: TextInput,
    pub service: TextInput,
}

impl NetworkForm {
    pub(super) fn show(&mut self, fields: Option<Fields>, kept: &NetworkSettings) {
        let typed = |kept: &str| TextInput::new(kept);
        *self = Self {
            open: fields,
            address: typed(&kept.fixed.address),
            for_https: typed(&kept.fixed.for_https),
            except: typed(&kept.fixed.except),
            script: typed(&kept.script.address),
            service: typed(""),
        };
    }

    pub(super) fn proxy(&self) -> FixedProxySettings {
        FixedProxySettings {
            address: self.address.text().to_string(),
            for_https: self.for_https.text().to_string(),
            except: self.except.text().to_string(),
        }
    }
}
