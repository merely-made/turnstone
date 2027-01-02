//! Durable intent is separate from the ephemeral witness on a rendered face.
//! A follow binding can show the next subject on redraw, never on release.
use super::{
    workflows::{Kind, Value},
    *,
};
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Rule {
    #[default]
    Current,
    Follow(String),
    Pin(String),
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Reading {
    #[default]
    Label,
    Pane,
    Subject,
    Selection,
    Zoom,
}
impl Reading {
    pub fn kind(self) -> Kind {
        match self {
            Self::Selection | Self::Zoom => Kind::Count,
            _ => Kind::Text,
        }
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Target {
    pub rule: Rule,
    pub reading: Reading,
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Source {
    /// Live showing only. Never a durable subject, provider or saved target.
    pub witness: Option<(u64, u64)>,
    pub pane: String,
    pub subject: String,
    pub name: String,
    pub selection: Option<u32>,
    pub zoom: Option<u32>,
}
impl Source {
    fn showing(&self) -> String {
        match self.witness {
            None => self.subject.clone(),
            Some((session, slot)) => format!("{}@{session}/{slot}", self.subject),
        }
    }
    pub fn read(&self, r: Reading) -> Result<Value, String> {
        Ok(match r {
            Reading::Pane => Value::Text(self.name.clone()),
            Reading::Subject => Value::Text(self.subject.clone()),
            Reading::Selection => Value::Count(self.selection.ok_or("Selection unavailable")?),
            Reading::Zoom => Value::Count(self.zoom.ok_or("Zoom unavailable")?),
            _ => return Err("Choose a reading".into()),
        })
    }
    pub fn describe(&self) -> String {
        format!(
            "{} · {} / {}",
            self.name,
            short(&self.pane),
            short(&self.subject)
        )
    }
}
fn short(s: &str) -> String {
    if let Some((prefix, tail)) = s.split_once('/') {
        if prefix.parse::<u64>().is_ok() {
            if let Some((_, view)) = tail.split_once('/') {
                return format!("{prefix}/{}", view.chars().take(8).collect::<String>());
            }
            return prefix.into();
        }
        // A document can appear twice. Its two pins must not look alike.
        if prefix != tail && tail.parse::<uuid::Uuid>().is_ok() {
            return tail.chars().take(8).collect();
        }
    }
    s.chars().take(8).collect()
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Sources {
    pub active: String,
    pub rows: Vec<Source>,
}
impl Sources {
    pub fn read(&self, r: Reading) -> Result<Value, String> {
        self.resolve(&Rule::Current)?.read(r)
    }
    pub fn resolve(&self, r: &Rule) -> Result<&Source, String> {
        self.rows
            .iter()
            .find(|s| match r {
                Rule::Current => self.active == s.pane,
                Rule::Follow(id) => &s.pane == id,
                Rule::Pin(id) => &s.subject == id,
            })
            .ok_or_else(|| format!("Target unavailable: {r:?}"))
    }
}
impl Library {
    pub fn presented(&self, sources: &Sources) -> Self {
        let mut view = self.clone();
        for m in view.definitions.values_mut().flat_map(|g| &mut g.members) {
            let unavailable = self.explain_unavailable(&m.binding.command);
            let Some(t) = self.targets.get(&m.key) else {
                if let Some(message) = unavailable {
                    m.label = message;
                }
                continue;
            };
            let source = sources.resolve(&t.rule).ok();
            let reading = source
                .filter(|_| self.check_reading(t.reading).is_ok())
                .and_then(|s| s.read(t.reading).ok());
            let text = unavailable.unwrap_or_else(|| match reading {
                Some(Value::Count(n)) if t.reading == Reading::Zoom => format!("{n}%"),
                Some(Value::Count(n)) => format!("{n} selected"),
                Some(Value::Text(s)) => short(&s),
                _ if t.reading == Reading::Label => m.label.clone(),
                _ => "Unavailable".into(),
            });
            if !matches!(t.rule, Rule::Current) {
                let (pane, subject) = source.map_or(("missing", "missing"), |s| {
                    (s.pane.as_str(), s.subject.as_str())
                });
                m.label = if source.is_some() {
                    format!(
                        "{text} · {} {}",
                        if matches!(t.rule, Rule::Pin(_)) {
                            "pin"
                        } else {
                            "pane"
                        },
                        short(if matches!(t.rule, Rule::Pin(_)) {
                            subject
                        } else {
                            pane
                        })
                    )
                } else {
                    "Target unavailable".into()
                };
                let subject = source.map_or_else(|| "missing".into(), Source::showing);
                let b = &mut m.binding;
                for id in [
                    &mut b.command,
                    &mut b.secondary,
                    &mut b.hold,
                    &mut b.wheel_up,
                    &mut b.wheel_down,
                ] {
                    if !id.is_empty() {
                        *id = format!("bound:{}:{}:{pane}:{subject}:{id}", self.revision, m.key)
                    }
                }
            } else {
                m.label = text
            }
        }
        view
    }
    pub fn resolve_bound<'a, 'b>(
        &self,
        id: &'a str,
        sources: &'b Sources,
    ) -> Option<(&'a str, &'b Source)> {
        let mut fields = id.strip_prefix("bound:")?.splitn(5, ':');
        if fields.next()?.parse::<u64>().ok()? != self.revision {
            return None;
        }
        let key = fields.next()?;
        let source = sources.resolve(&self.targets.get(key)?.rule).ok()?;
        if fields.next()? != source.pane || fields.next()? != source.showing() {
            return None;
        }
        let cmd = fields.next()?;
        self.check_operation(cmd).ok()?;
        self.definitions
            .values()
            .flat_map(|g| &g.members)
            .any(|f| f.key == key && f.binding.actions().contains(&cmd))
            .then_some((cmd, source))
    }
}
