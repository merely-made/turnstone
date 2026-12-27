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
/// Columns are alternative structural uses of the same cells, not copies
/// of the supplied values. Reading the table itself follows row order only.
fn columns(r: &mut Reading, sheet: &str, first: usize) {
    let mut columns = BTreeMap::<u32, Vec<String>>::new();
    for p in r.parts[first..].iter().filter(|p| p.kind == "table.cell") {
        if let Some((_, Ok(col))) = p.id.rsplit_once('/').map(|(x, y)| (x, y.parse::<u32>())) {
            columns.entry(col).or_default().push(p.id.clone());
        }
    }
    for (col, cells) in columns {
        let key = format!("{sheet}/column/{col}");
        let mut p = Part::new(
            &key,
            "table.column",
            format!("Column {}", u64::from(col) + 1),
        )
        .role("column");
        p.selectors.push(Selector::Native {
            scheme: "sheet-column/1".into(),
            value: key.clone(),
        });
        r.push(Some(sheet), p);
        for cell in cells {
            r.connect(&key, &cell, "includes");
        }
    }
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
    columns(r, "csv", 0);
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
        let first = r.parts.len();
        // A formula may have no cached value, or extend outside the value
        // rectangle. Never evaluate it, and do not lose its original address.
        let mut cells = BTreeMap::new();
        let start = data.start().unwrap_or_default();
        for (y, x, v) in data.used_cells() {
            cells.insert(
                (start.0 + y as u32, start.1 + x as u32),
                (v.to_string(), None),
            );
        }
        match book.worksheet_formula(&s.name) {
            Ok(formulas) => {
                let start = formulas.start().unwrap_or_default();
                for (y, x, f) in formulas.used_cells() {
                    cells
                        .entry((start.0 + y as u32, start.1 + x as u32))
                        .or_default()
                        .1 = Some(f.clone());
                }
            },
            Err(_) => r
                .limitations
                .push(format!("{}: formula layer unavailable", s.name)),
        }
        let mut current = None;
        for ((y, x), (value, f)) in cells {
            if current != Some(y) {
                row(r, &key, y);
                current = Some(y);
            }
            cell(r, &format!("{key}/{y}"), x, &value, f.as_deref());
        }
        columns(r, &key, first);
        let regions = match &mut book {
            calamine::Sheets::Xlsx(x) => x.worksheet_merge_cells(&s.name).and_then(Result::ok),
            calamine::Sheets::Xls(x) => x.worksheet_merge_cells(&s.name),
            _ => None,
        };
        if let Some(regions) = regions {
            let index = r.parts[first..]
                .iter()
                .map(|p| p.id.clone())
                .collect::<std::collections::BTreeSet<_>>();
            for (number, region) in regions.into_iter().enumerate() {
                let ((a, b), (c, d)) = (region.start, region.end);
                let id = format!("{key}/merge/{number}");
                let mut range = Part::new(
                    &id,
                    "table.merged",
                    format!("Merged {}:{} – {}:{}", a + 1, b + 1, c + 1, d + 1),
                )
                .role("range");
                range.selectors.push(Selector::Native {
                    scheme: "sheet-rectangle/1".into(),
                    value: format!("{key}/{a}/{b}/{c}/{d}"),
                });
                r.push(Some(&key), range);
                let anchor = format!("{key}/{a}/{b}");
                if index.contains(&anchor) {
                    r.connect(&id, &anchor, "includes");
                }
            }
        } else {
            r.limitations
                .push(format!("{}: merge map unavailable", s.name));
        }
    }
    r.limitations.push(
        "Values and formulas are supplied snapshots. Missing inputs and empty cells are not inferred".into(),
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
