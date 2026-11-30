use anyhow::{Context, Result, bail};
use calamine::{Data, Reader, open_workbook_auto};
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

#[derive(Clone, Debug)]
pub enum NativeOfficeDoc {
    Workbook(Vec<Sheet>),
}

/// Spreadsheets render natively as interactive tabbed grids via `calamine`.
/// Word & PowerPoint documents convert on the fly to cached PDFs so they get
/// pixel-perfect 220-DPI rendering with click-and-drag text selection.
pub fn is_native_office(kind: &str) -> bool {
    matches!(kind, "XLSX" | "XLS" | "ODS")
}

pub fn parse_office_file(
    source: &Path,
    _topic_id: u64,
    _revision: &str,
    kind: &str,
) -> Result<NativeOfficeDoc> {
    match kind {
        "XLSX" | "XLS" | "ODS" => parse_workbook_file(source).map(NativeOfficeDoc::Workbook),
        _ => bail!("Unsupported native Office format: {kind}"),
    }
}

fn parse_workbook_file(source: &Path) -> Result<Vec<Sheet>> {
    let mut wb = open_workbook_auto(source).context("Could not open spreadsheet")?;
    let names = wb.sheet_names().to_vec();
    let mut sheets = Vec::new();
    for name in names {
        if let Ok(range) = wb.worksheet_range(&name) {
            let mut rows = Vec::new();
            for r in range.rows().take(500) {
                let cells: Vec<String> = r
                    .iter()
                    .take(50)
                    .map(|c| match c {
                        Data::Empty => String::new(),
                        Data::String(s) => s.clone(),
                        Data::Float(f) => {
                            if f.fract().abs() < 1e-9 {
                                format!("{}", *f as i64)
                            } else {
                                format!("{f:.2}")
                            }
                        }
                        Data::Int(i) => i.to_string(),
                        Data::Bool(b) => b.to_string(),
                        other => other.to_string(),
                    })
                    .collect();
                if cells.iter().any(|c| !c.is_empty()) {
                    rows.push(cells);
                }
            }
            sheets.push(Sheet { name, rows });
        }
    }
    if sheets.is_empty() {
        bail!("Spreadsheet contains no readable worksheets.");
    }
    Ok(sheets)
}
