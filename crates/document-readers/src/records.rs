use super::*;
use calamine::{Reader, SheetVisible};
use std::collections::BTreeMap;

fn row(r: &mut Reading, sheet: &str, index: u32) -> String {
    let id = format!("{sheet}/{index}");
    r.push(
        Some(sheet),
        Part::new(&id, "table.row", format!("Row {}", u64::from(index) + 1)).role("row"),
    );
    id
}
fn cell(r: &mut Reading, row: &str, col: u32, value: &str, formula: Option<&str>) {
    let id = format!("{row}/{col}");
    let mut p = text(&id, "table.cell", value).role("cell");
    p.selectors.push(Selector::Native {
        scheme: "sheet-row-column/1".into(),
        value: id.clone(),
    });
    r.push(Some(row), p);
    if let Some(formula) = formula.filter(|s| !s.is_empty()) {
        r.push(
            Some(&id),
            text(format!("{id}/formula"), "sheet.formula", formula).role("formula"),
        );
    }
}
pub fn csv(r: &mut Reading, bytes: &[u8], delimiter: u8) -> Result<(), String> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .has_headers(false)
        .from_reader(bytes);
    r.push(None, Part::new("csv", "csv.table", "Table").role("table"));
    for (i, line) in reader.records().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        let key = row(r, "csv", i as u32);
        for (n, v) in line.iter().enumerate() {
            cell(r, &key, n as u32, v, None)
        }
    }
    Ok(())
}
pub fn workbook(r: &mut Reading, bytes: &[u8]) -> Result<(), String> {
    let mut book =
        calamine::open_workbook_auto_from_rs(Input::new(bytes)).map_err(|e| e.to_string())?;
    let sheets = book.sheets_metadata().to_vec();
    for (n, s) in sheets.into_iter().enumerate() {
        if s.visible != SheetVisible::Visible {
            r.limitations.push("Hidden sheet omitted".into());
            continue;
        }
        let key = format!("sheet:{n}");
        r.push(None, Part::new(&key, "sheet", &s.name).role("table"));
        let data = book.worksheet_range(&s.name).map_err(|e| e.to_string())?;
        let formulas = book.worksheet_formula(&s.name).ok();
        let start = data.start().unwrap_or_default();
        for (i, values) in data.rows().enumerate() {
            let number = start.0 + i as u32;
            let id = row(r, &key, number);
            for (col, v) in values.iter().enumerate() {
                let c = start.1 + col as u32;
                let formula = formulas
                    .as_ref()
                    .and_then(|sheet| sheet.get_value((number, c)))
                    .map(String::as_str);
                cell(r, &id, c, &v.to_string(), formula);
            }
        }
    }
    r.limitations.push(
        "Cell values are supplied snapshots; merges and missing inputs are not inferred".into(),
    );
    Ok(())
}

pub fn json(r: &mut Reading, bytes: &[u8]) -> Result<(), String> {
    use serde_json::Value;
    let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let mut pending = vec![(None::<String>, "#".to_string(), &value)];
    let mut references = vec![];
    let mut anchors = BTreeMap::new();
    while let Some((parent, path, v)) = pending.pop() {
        let name = path.rsplit('/').next().unwrap_or(&path);
        let mut p = match v {
            Value::Object(fields) => {
                for (k, item) in fields.iter().rev() {
                    pending.push((
                        Some(path.clone()),
                        format!("{path}/{}", k.replace('~', "~0").replace('/', "~1")),
                        item,
                    ));
                }
                if let Some(id) = v.get("@id").and_then(Value::as_str) {
                    anchors
                        .entry(id)
                        .and_modify(|k| *k = None)
                        .or_insert(Some(path.clone()));
                }
                if let Some(target) = v.get("$ref").and_then(Value::as_str) {
                    references.push((path.clone(), target))
                }
                Part::new(&path, "json.object", name).role("record")
            },
            Value::Array(items) => {
                for (n, item) in items.iter().enumerate().rev() {
                    pending.push((Some(path.clone()), format!("{path}/{n}"), item));
                }
                Part::new(&path, "json.array", name).role("collection")
            },
            _ => {
                let mut p = text(&path, "json.value", &v.to_string()).role("cell");
                p.label = format!("{name}: {}", p.label);
                if let Some(s) = v.as_str() {
                    references.push((path.clone(), s))
                }
                p
            },
        };
        if let Some(id) = v
            .get("@id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
        {
            p.native_id = Some(format!("record:{id}"));
        }
        p.selectors.push(Selector::Native {
            scheme: "json-pointer/1".into(),
            value: path.clone(),
        });
        r.push(parent.as_deref(), p);
    }
    unique_identities(r);
    let paths: std::collections::BTreeSet<_> = r.parts.iter().map(|p| p.id.clone()).collect();
    for (from, key) in references {
        if let Some(Some(to)) = anchors.get(key) {
            if &from != to {
                r.connect(&from, to, "reference")
            }
        } else if paths.contains(key) {
            r.connect(&from, key, "reference")
        }
    }
    Ok(())
}
