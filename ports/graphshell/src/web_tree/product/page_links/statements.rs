use std::collections::BTreeMap;

use cambium::el;
use graphshell::page_links::KeptPageLinks;
use graphshell::page_links::statements::{KeptStatement, KeptStatements};

use super::{Child, LISTED};

/// Names for the things a page describes without giving them an address.
struct Unnamed<'a>(BTreeMap<&'a str, usize>);

impl<'a> Unnamed<'a> {
    fn of(shown: &[&'a KeptStatement]) -> Self {
        let mut names = BTreeMap::new();
        for statement in shown {
            for label in [&statement.about, &statement.value] {
                if label.starts_with("_:") && !names.contains_key(label.as_str()) {
                    names.insert(label.as_str(), names.len() + 1);
                }
            }
        }
        Self(names)
    }

    fn say(&self, page: &str, text: &str) -> String {
        match self.0.get(text) {
            Some(number) => format!("Unnamed item {number}"),
            None if text == page => "This page".into(),
            None => text.to_owned(),
        }
    }
}

pub(super) fn section(record: &KeptPageLinks) -> Vec<Child> {
    let Some(statements) = record.statements.as_ref().filter(|read| read.total > 0) else {
        return Vec::new();
    };
    let KeptStatements { kept, total, .. } = statements;
    let shown: Vec<_> = kept.iter().take(LISTED).collect();
    let names = Unnamed::of(&shown);
    let mut subjects: Vec<(&str, Vec<&KeptStatement>)> = Vec::new();
    for statement in &shown {
        match subjects
            .iter_mut()
            .find(|(about, _)| *about == statement.about)
        {
            Some((_, rows)) => rows.push(statement),
            None => subjects.push((&statement.about, vec![statement])),
        }
    }
    let mut children: Vec<Child> = vec![
        Box::new(el("h4", "What the page's data says")),
        Box::new(el(
            "p",
            "The page's author wrote this for other programs to read. It is their word and has not been checked.",
        )),
    ];
    for (about, rows) in subjects {
        let rows: Vec<_> = rows
            .into_iter()
            .map(|statement| {
                el(
                    "li",
                    format!(
                        "{}: {}",
                        statement.property_name(),
                        names.say(&record.url, &statement.value)
                    ),
                )
                .attr(
                    "title",
                    format!(
                        "{} · data block {}",
                        statement.property,
                        statement.block + 1
                    ),
                )
                .attr("data-page-statement", statement.property.clone())
            })
            .collect();
        let about = names.say(&record.url, about);
        children.push(Box::new(el("h5", about.clone())));
        children.push(Box::new(el("ul", rows).attr("aria-label", about)));
    }
    if *total > shown.len() {
        children.push(Box::new(el(
            "p",
            format!(
                "{} more statements are not listed here.",
                total - shown.len()
            ),
        )));
    }
    children
}
