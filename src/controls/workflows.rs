//! Local command circuits. Wire order and child revisions, not editor row
//! positions, determine which requests an activation can issue.
use super::*;
#[path = "workflow_copy.rs"]
mod package;
pub use package::Package;
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub id: String,
    pub revision: u64,
    pub name: String,
    pub steps: Vec<Step>,
    pub output: String,
}
impl Default for Program {
    fn default() -> Self {
        Self {
            id: key(),
            revision: 0,
            name: "New workflow".into(),
            steps: vec![],
            output: String::new(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub when: Option<(String, bool)>,
    pub op: Op,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    Command(String),
    Child(String),
    Reading(subjects::Reading),
    Text(String),
    Count(u32),
    Flag(bool),
    Equal(String, String),
    Not(String),
    Both(String, String),
    Choose(String, String, String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Count,
    Flag,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Count(u32),
    Flag(bool),
    Skipped,
}
impl Op {
    pub fn inputs(&self) -> Vec<&str> {
        match self {
            Self::Equal(a, b) | Self::Both(a, b) => vec![a, b],
            Self::Not(a) => vec![a],
            Self::Choose(a, b, c) => vec![a, b, c],
            _ => vec![],
        }
    }
    pub fn connect(&mut self, port: usize, source: String) {
        match (self, port) {
            (Self::Equal(a, _) | Self::Both(a, _) | Self::Not(a) | Self::Choose(a, _, _), 0) => {
                *a = source
            },
            (Self::Equal(_, b) | Self::Both(_, b) | Self::Choose(_, b, _), 1) => *b = source,
            (Self::Choose(_, _, c), 2) => *c = source,
            _ => {},
        }
    }
}
impl Program {
    pub fn command(&self) -> String {
        format!("workflow:{}", self.id)
    }
    pub fn encode(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn decode(text: &str) -> Result<Self> {
        toml::from_str(text).map_err(|e| e.to_string())
    }
    pub fn append(&mut self, op: Op) {
        let id = (1..)
            .map(|i| format!("s{i}"))
            .find(|id| !self.steps.iter().any(|s| s.id == *id))
            .unwrap();
        let after = (!self.output.is_empty())
            .then(|| self.output.clone())
            .into_iter()
            .collect();
        self.steps.push(Step {
            id: id.clone(),
            after,
            when: None,
            op,
        });
        self.output = id;
    }
    fn plan(&self, lib: &Library, budget: &mut usize, depth: usize) -> Result<(Vec<Step>, Kind)> {
        if depth > 16 || self.steps.is_empty() || self.steps.len() > *budget {
            return Err("Empty, recursive or oversized workflow (256 steps, 16 levels)".into());
        }
        *budget -= self.steps.len();
        let mut ordered = vec![];
        let mut types = BTreeMap::<String, Kind>::new();
        let mut effects = BTreeSet::<String>::new();
        let mut ancestors = BTreeMap::<String, BTreeSet<String>>::new();
        while ordered.len() < self.steps.len() {
            let next = self
                .steps
                .iter()
                .filter(|s| !types.contains_key(&s.id))
                .filter(|s| {
                    s.after
                        .iter()
                        .chain(s.when.iter().map(|w| &w.0))
                        .all(|id| types.contains_key(id))
                        && s.op.inputs().iter().all(|i| types.contains_key(*i))
                })
                .min_by_key(|s| &s.id)
                .ok_or("Duplicate, dangling wire or cycle")?;
            let id = &next.id;
            if id.is_empty() || id.len() > 80 || id.contains('/') {
                return Err("Invalid call site".into());
            }
            let mut deps = BTreeSet::new();
            for source in next
                .after
                .iter()
                .map(String::as_str)
                .chain(next.when.iter().map(|g| g.0.as_str()))
                .chain(next.op.inputs())
            {
                deps.insert(source.to_owned());
                deps.extend(ancestors[source].iter().cloned());
            }
            if next
                .when
                .as_ref()
                .is_some_and(|(g, _)| types[g] != Kind::Flag)
            {
                return Err(format!("{id}: branch needs a flag"));
            }
            // A join can read just the chosen arm. Other consumers must
            // run under the producer's guard or the input could be absent.
            let guard = |source: &str| {
                self.steps
                    .iter()
                    .find(|s| s.id == source)
                    .and_then(|s| s.when.as_ref())
            };
            if next.when.as_ref().is_some_and(|(g, _)| guard(g).is_some()) {
                return Err(format!("{id}: branch condition may be absent"));
            }
            for (i, input) in next.op.inputs().iter().enumerate() {
                if let Some((g, value)) = guard(input) {
                    let exclusive = matches!(&next.op,Op::Choose(condition,_,_) if i>0&&condition==g&&*value==(i==1));
                    if !exclusive && guard(input) != next.when.as_ref() {
                        return Err(format!("{id}: input {input} may be absent"));
                    }
                }
            }
            if matches!(next.op, Op::Command(_) | Op::Child(_)) {
                let unordered = effects.difference(&deps).any(|prior| {
                    // Only opposite arms of the same condition are mutually exclusive.
                    !matches!(
                        (guard(prior), next.when.as_ref()),
                        (Some((l, x)), Some((r, y))) if l == r && x != y
                    )
                });
                if unordered {
                    return Err(format!(
                        "{id}: connect an explicit after wire between requests"
                    ));
                }
                effects.insert(id.clone());
            }
            let ty = match &next.op {
                Op::Child(child) => lib.workflow(child)?.plan(lib, budget, depth + 1)?.1,
                Op::Command(cmd)
                    if !cmd.is_empty()
                        && !["circuit:", "workflow:", "bound:"]
                            .iter()
                            .any(|prefix| cmd.starts_with(prefix)) =>
                {
                    Kind::Flag
                },
                Op::Reading(r) => r.kind(),
                Op::Flag(_) => Kind::Flag,
                Op::Text(_) => Kind::Text,
                Op::Count(_) => Kind::Count,
                Op::Not(a) if types[a] == Kind::Flag => Kind::Flag,
                Op::Both(a, b) if types[a] == Kind::Flag && types[b] == Kind::Flag => Kind::Flag,
                Op::Equal(a, b) if types[a] == types[b] => Kind::Flag,
                Op::Choose(g, a, b) if types[g] == Kind::Flag && types[a] == types[b] => types[a],
                _ => return Err(format!("{id}: incompatible ports or invalid operation")),
            };
            ordered.push(next.clone());
            types.insert(id.clone(), ty);
            ancestors.insert(id.clone(), deps);
        }
        let output = *types.get(&self.output).ok_or("Connect an output")?;
        if !effects
            .iter()
            .all(|i| *i == self.output || ancestors[&self.output].contains(i))
        {
            return Err("Output must wait for all requests".into());
        }
        Ok((ordered, output))
    }
}
impl Library {
    pub fn workflow(&self, id: &str) -> Result<&Program> {
        self.workflows
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| format!("Missing workflow {id}"))
    }
    /// Copy preserves authored names. When two programs have the same name,
    /// distinguish their buttons and palette entries without renaming either.
    pub fn workflow_label(&self, p: &Program) -> String {
        if self
            .workflows
            .iter()
            .any(|q| q.id != p.id && q.name == p.name)
        {
            let prefix: String = p.id.chars().take(8).collect();
            let ambiguous = self
                .workflows
                .iter()
                .any(|q| q.id != p.id && q.name == p.name && q.id.starts_with(&prefix));
            let suffix = if ambiguous { &p.id } else { &prefix };
            format!("{} · {suffix}", p.name)
        } else {
            p.name.clone()
        }
    }
    pub fn validate_workflows(&self) -> Result<()> {
        let mut ids = BTreeSet::new();
        for p in &self.workflows {
            if p.name.trim().is_empty() || p.id.parse::<uuid::Uuid>().is_err() || !ids.insert(&p.id)
            {
                return Err("Invalid workflow identity or name".into());
            }
            p.plan(self, &mut 256, 0)?;
        }
        Ok(())
    }
    pub fn activate(&mut self, mut p: Program) -> Result<Program> {
        let rev = self.workflow(&p.id).map_or(0, |old| old.revision);
        if rev != p.revision {
            return Err("Revision changed. Reopen or save a copy.".into());
        }
        p.revision = rev.checked_add(1).ok_or("Invalid revision")?;
        let mut next = self.clone();
        next.workflows.retain(|q| q.id != p.id);
        next.workflows.push(p.clone());
        next.validate_workflows()?;
        *self = next;
        Ok(p)
    }
}
#[derive(Clone, Debug)]
pub struct Trace {
    pub id: String,
    pub steps: Vec<String>,
    pub programs: Vec<Program>,
    pub status: String,
}
#[derive(Clone, Debug)]
struct Frame {
    path: String,
    output: String,
    steps: std::collections::VecDeque<Step>,
    values: BTreeMap<String, Value>,
    site: String,
}
#[derive(Clone, Debug)]
pub struct Run {
    pub trace: Trace,
    frames: Vec<Frame>,
    plans: BTreeMap<String, Vec<Step>>,
    pub samples: subjects::Sources,
    pub commands: BTreeSet<String>,
    providers: Option<BTreeMap<String, String>>,
}
impl Run {
    pub fn start(l: &Library, id: &str, samples: subjects::Sources) -> Result<Self> {
        let mut run = Self {
            trace: Trace {
                id: key(),
                steps: vec![],
                programs: vec![],
                status: "Paused".into(),
            },
            frames: vec![],
            plans: BTreeMap::new(),
            samples,
            commands: BTreeSet::new(),
            providers: None,
        };
        run.pin(l, id)?;
        run.enter(id, "root")?;
        Ok(run)
    }
    fn pin(&mut self, lib: &Library, id: &str) -> Result<()> {
        if self.plans.contains_key(id) {
            return Ok(());
        }
        let program = lib.workflow(id)?;
        let (plan, _) = program.plan(lib, &mut 256, 0)?;
        self.trace.programs.push(program.clone());
        for step in &plan {
            match &step.op {
                Op::Child(child) => self.pin(lib, child)?,
                Op::Command(cmd) => {
                    lib.check_operation(cmd)?;
                    self.commands.insert(cmd.clone());
                },
                Op::Reading(r) => {
                    lib.check_reading(*r)?;
                },
                _ => {},
            }
        }
        self.plans.insert(id.to_owned(), plan);
        Ok(())
    }
    fn enter(&mut self, id: &str, site: &str) -> Result<()> {
        let p = self
            .trace
            .programs
            .iter()
            .find(|p| p.id == id)
            .ok_or("Missing revision")?;
        let path = format!(
            "{}/{site}:{}@{}",
            self.frames.last().map_or("", |f| &f.path),
            p.name,
            p.revision
        );
        self.frames.push(Frame {
            path,
            output: p.output.clone(),
            steps: self.plans[id].clone().into(),
            values: BTreeMap::new(),
            site: site.into(),
        });
        Ok(())
    }
    /// Resolve the entire plan before effects. A paused activation may not take
    /// a replacement command or inherit a newly expanded scope on resume.
    pub fn admit(&mut self, offer: impl Fn(&str) -> Option<String>) {
        let mut current = BTreeMap::new();
        for id in &self.commands {
            let Some(version) = offer(id) else {
                self.stop(format!("Operation unavailable: {id}"));
                return;
            };
            current.insert(id.clone(), version);
        }
        if self.providers.as_ref().is_some_and(|old| *old != current) {
            self.stop("Stopped: provider or grant changed".into())
        } else {
            self.providers = Some(current)
        }
    }
    pub fn done(&self) -> bool {
        self.frames.is_empty()
    }
    pub fn stop(&mut self, why: String) {
        self.frames.clear();
        self.trace.status = why;
    }
    pub fn advance(&mut self, request: impl FnOnce(&str) -> Result<()>) {
        if self.done() {
            return;
        }
        if let Err(e) = self.step(request) {
            self.stop(format!("Stopped: {e}"))
        }
    }
    fn step(&mut self, request: impl FnOnce(&str) -> Result<()>) -> Result<()> {
        let f = self.frames.last_mut().ok_or("Finished")?;
        let Some(step) = f.steps.pop_front() else {
            let v = f.values[&f.output].clone();
            let site = f.site.clone();
            self.frames.pop();
            if let Some(parent) = self.frames.last_mut() {
                parent.values.insert(site, v);
            } else {
                self.trace.status = match v {
                    Value::Flag(b) => format!("Finished: {b}"),
                    Value::Text(s) => format!("Finished: {s}"),
                    Value::Count(n) => format!("Finished: {n}"),
                    Value::Skipped => "Output skipped".into(),
                }
            }
            return Ok(());
        };
        let mut caption = format!("{}/{} · {:?}", f.path, step.id, step.op);
        let value = |key: &str| match &f.values[key] {
            Value::Skipped => Err(format!("{}: inactive input {key}", step.id)),
            v => Ok(v.clone()),
        };
        let flag = |key: &str| value(key).map(|v| v == Value::Flag(true));
        let result = if let Some((gate, want)) = &step.when
            && flag(gate)? != *want
        {
            Value::Skipped
        } else {
            match &step.op {
                Op::Command(id) => match request(id) {
                    Ok(()) => {
                        caption.push_str(" · dispatched");
                        Value::Flag(true)
                    },
                    Err(e) => {
                        self.trace.steps.push(format!("{caption} · refused: {e}"));
                        return Err(e);
                    },
                },
                Op::Child(child) => {
                    self.trace.steps.push(caption);
                    return self.enter(child, &step.id);
                },
                Op::Reading(r) => self.samples.read(*r)?,
                Op::Count(n) => Value::Count(*n),
                Op::Flag(b) => Value::Flag(*b),
                Op::Text(s) => Value::Text(s.clone()),
                Op::Equal(a, b) => Value::Flag(value(a)? == value(b)?),
                Op::Not(a) => Value::Flag(!flag(a)?),
                Op::Both(a, b) => Value::Flag(flag(a)? & flag(b)?),
                Op::Choose(g, a, b) => value(if flag(g)? { a } else { b })?,
            }
        };
        self.trace.steps.push(format!("{caption} → {result:?}"));
        f.values.insert(step.id, result);
        Ok(())
    }
}
#[derive(Default)]
pub struct Desk {
    pub paused: Option<Run>,
    pub traces: Vec<Trace>,
    pub sources: subjects::Sources,
}
impl Desk {
    /// An unknown saved action must not consume or implicitly resume a run.
    pub fn continuation(&mut self, action: &str) -> Result<Run> {
        if !matches!(action, "circuit:step" | "circuit:resume" | "circuit:cancel") {
            return Err("Unknown workflow action".into());
        }
        self.paused.take().ok_or_else(|| "No paused run".into())
    }
    pub fn record(&mut self, run: Run) {
        self.traces.insert(0, run.trace);
        self.traces.truncate(12);
    }
}
