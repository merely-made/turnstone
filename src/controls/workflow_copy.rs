//! Portable copies contain inert definitions and external requirements, never
//! grants, contacts, user data sampled during execution, or execution state.
use super::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    format: u32,
    root: String,
    programs: Vec<Program>,
    pub requires: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    contracts: BTreeMap<String, hest::declarations::Saved>,
}
impl Package {
    pub fn export(library: &Library, root: &str) -> Result<String> {
        let run = Run::start(library, root, Default::default())?;
        toml::to_string_pretty(&Self {
            format: 1,
            root: root.into(),
            programs: run.trace.programs.clone(),
            contracts: library.export_contracts(&run.commands, &run.trace.programs)?,
            requires: run.commands,
        })
        .map_err(|e| e.to_string())
    }
    pub fn review(text: &str) -> Result<Self> {
        if text.len() > 1024 * 1024 {
            return Err("Package exceeds 1 MiB".into());
        }
        let package: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        if package.format != 1 || package.programs.len() > 256 {
            return Err("Unsupported package".into());
        }
        let lib = Library {
            workflows: package.programs.clone(),
            operations: package.contracts.clone(),
            ..Default::default()
        };
        lib.validate_workflows()?;
        let run = Run::start(&lib, &package.root, Default::default())?;
        if run.commands != package.requires || run.trace.programs.len() != lib.workflows.len() {
            return Err("Requirements or reachable programs differ from the manifest".into());
        }
        if run
            .commands
            .iter()
            .any(|id| super::operations::needs_contract(id) && !package.contracts.contains_key(id))
        {
            return Err("Ambiguous command in legacy copy: review on the source host".into());
        }
        if package.contracts.values().any(|s| {
            !matches!(s.provider, hest::declarations::ProviderRule::Follow)
                || s.explanation.is_some()
        }) || (!package.contracts.is_empty()
            && lib.export_contracts(&run.commands, &run.trace.programs)? != package.contracts)
        {
            return Err("Unexpected private or changed operation in copy".into());
        }
        Ok(package)
    }
    pub fn copy(self, lib: &mut Library) -> Result<Program> {
        let remap: BTreeMap<_, _> = self
            .programs
            .iter()
            .map(|p| (p.id.clone(), key()))
            .collect();
        let mut copy = lib.clone();
        for (id, saved) in self.contracts {
            if let Some(previous) = copy.operations.get(&id) {
                if previous.operation != saved.operation
                    || previous.signature != saved.signature
                    || previous.meaning_id != saved.meaning_id
                {
                    return Err(format!("Review contract change: {id}"));
                }
            } else {
                copy.operations.insert(id, saved);
            }
        }
        for mut p in self.programs {
            p.id = remap[&p.id].clone();
            p.revision = 1;
            for s in &mut p.steps {
                if let Op::Child(id) = &mut s.op {
                    *id = remap[id].clone()
                }
            }
            copy.workflows.push(p);
        }
        copy.restore_operations();
        copy.validate_workflows()?;
        let root = copy.workflow(&remap[&self.root])?.clone();
        *lib = copy;
        Ok(root)
    }
}
