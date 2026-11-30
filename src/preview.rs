use crate::cache;
use anyhow::{Context, Result, bail};
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use mupdf::{Colorspace, Document as MuDocument, Matrix, TextExtractOptions};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
};

static LIBREOFFICE_LOCK: Mutex<()> = Mutex::new(());

pub const INITIAL_RENDER_PAGES: usize = 40;
pub const PAGE_CHUNK_SIZE: usize = 40;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PdfWord {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PdfLink {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub uri: String,
    pub dest_page: Option<usize>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PdfPageLayout {
    pub aspect: f32,
    pub words: Vec<PdfWord>,
    #[serde(default)]
    pub links: Vec<PdfLink>,
}

impl PdfPageLayout {
    pub fn plain_text(&self) -> String {
        self.words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn hit_word(&self, nx: f32, ny: f32) -> Option<usize> {
        if let Some(ix) = self.words.iter().position(|w| {
            nx >= w.x0 - 0.004 && nx <= w.x1 + 0.004 && ny >= w.y0 - 0.004 && ny <= w.y1 + 0.004
        }) {
            return Some(ix);
        }
        self.words
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = ((a.x0 + a.x1) * 0.5 - nx).powi(2)
                    + (((a.y0 + a.y1) * 0.5 - ny) * 3.0).powi(2);
                let db = ((b.x0 + b.x1) * 0.5 - nx).powi(2)
                    + (((b.y0 + b.y1) * 0.5 - ny) * 3.0).powi(2);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(ix, _)| ix)
    }

    pub fn hit_link(&self, nx: f32, ny: f32) -> Option<&PdfLink> {
        self.links
            .iter()
            .find(|l| nx >= l.x0 && nx <= l.x1 && ny >= l.y0 && ny <= l.y1)
    }
}

pub fn is_previewable(kind: &str) -> bool {
    matches!(
        kind,
        "PDF" | "DOCX" | "DOC" | "PPTX" | "PPT" | "XLSX" | "XLS" | "ODT" | "ODP" | "ODS"
    )
}

fn find_bin(names: &[&str]) -> Option<PathBuf> {
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    for name in names {
        let fixed = PathBuf::from("/usr/bin").join(name);
        if fixed.is_file() {
            return Some(fixed);
        }
    }
    None
}

pub fn preview_target_dir(topic_id: u64, revision: &str) -> PathBuf {
    let safe_rev: String = if revision.is_empty() {
        "v0".into()
    } else {
        revision
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .take(32)
            .collect()
    };
    cache::cache_dir()
        .join("previews")
        .join(format!("{topic_id}-{safe_rev}"))
}

/// Ensures we have a local PDF file for the given source (returning `source` directly for PDFs,
/// or converting Word/PowerPoint on the fly via warm LibreOffice and caching `converted.pdf`).
pub fn ensure_pdf_path(
    source: &Path,
    topic_id: u64,
    revision: &str,
    kind: &str,
    cache_limit_mb: u64,
) -> Result<PathBuf> {
    if kind == "PDF" {
        return Ok(source.to_path_buf());
    }
    let previews_root = cache::cache_dir().join("previews");
    crate::api::private_dir(&previews_root)?;
    let target_dir = preview_target_dir(topic_id, revision);
    crate::api::private_dir(&target_dir)?;
    let converted_pdf = target_dir.join("converted.pdf");
    if converted_pdf.is_file() {
        return Ok(converted_pdf);
    }

    let soffice = find_bin(&["soffice", "libreoffice"]).context(
        "LibreOffice (`soffice`) is required to preview Word/PowerPoint documents.",
    )?;
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let lo_tmp = previews_root.join(format!("lo-{}-{unique}", std::process::id()));
    crate::api::private_dir(&lo_tmp)?;

    let res = (|| -> Result<PathBuf> {
        let lo_profile = cache::cache_dir().join("lo-profile");
        crate::api::private_dir(&lo_profile)?;
        let _guard = LIBREOFFICE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let status = Command::new(soffice)
            .arg("--headless")
            .arg("--nologo")
            .arg("--nodefault")
            .arg("--nofirststartwizard")
            .arg("--norestore")
            .arg(format!("-env:UserInstallation=file://{}", lo_profile.display()))
            .arg("--convert-to")
            .arg("pdf")
            .arg("--outdir")
            .arg(&lo_tmp)
            .arg(source)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .context("Failed to run LibreOffice headless conversion")?;
        drop(_guard);
        if !status.success() {
            bail!("LibreOffice could not convert this {kind} file to PDF.");
        }
        let produced = fs::read_dir(&lo_tmp)?
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
            })
            .context("LibreOffice did not produce a PDF preview.")?;
        fs::copy(&produced, &converted_pdf).context("Could not cache converted PDF")?;
        if cache_limit_mb > 0 {
            let _ = cache::enforce_preview_cache_limit(cache_limit_mb * 1024 * 1024);
        }
        Ok(converted_pdf)
    })();

    let _ = fs::remove_dir_all(&lo_tmp);
    res
}

/// Extracts all page aspect ratios, normalized word bounding boxes, and clickable links in-process
/// using bundled MuPDF (~10–30ms for a typical lecture deck, zero subprocesses).
pub fn inspect_pdf_layouts(pdf_path: &Path) -> Result<(usize, Vec<PdfPageLayout>)> {
    let doc = MuDocument::open(pdf_path)
        .map_err(|e| anyhow::anyhow!("MuPDF could not open PDF: {e}"))?;
    let total = doc
        .page_count()
        .map_err(|e| anyhow::anyhow!("MuPDF page_count failed: {e}"))?
        .max(0) as usize;
    let mut layouts = Vec::with_capacity(total);
    for ix in 0..total {
        let Ok(page) = doc.load_page(ix as i32) else {
            layouts.push(PdfPageLayout {
                aspect: 1.414,
                ..Default::default()
            });
            continue;
        };
        let bounds = page.bounds().unwrap_or(mupdf::Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 595.0,
            y1: 842.0,
        });
        let w = (bounds.x1 - bounds.x0).max(1.0);
        let h = (bounds.y1 - bounds.y0).max(1.0);
        let aspect = (h / w).clamp(0.35, 2.5);

        let words = page
            .words(TextExtractOptions::default())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|tw| {
                let text = tw.text.trim().to_owned();
                if text.is_empty() {
                    return None;
                }
                Some(PdfWord {
                    x0: ((tw.bounds.x0 - bounds.x0) / w).clamp(0.0, 1.0),
                    y0: ((tw.bounds.y0 - bounds.y0) / h).clamp(0.0, 1.0),
                    x1: ((tw.bounds.x1 - bounds.x0) / w).clamp(0.0, 1.0),
                    y1: ((tw.bounds.y1 - bounds.y0) / h).clamp(0.0, 1.0),
                    text,
                })
            })
            .collect();

        let links = page
            .links()
            .into_iter()
            .flatten()
            .map(|l| PdfLink {
                x0: ((l.bounds.x0 - bounds.x0) / w).clamp(0.0, 1.0),
                y0: ((l.bounds.y0 - bounds.y0) / h).clamp(0.0, 1.0),
                x1: ((l.bounds.x1 - bounds.x0) / w).clamp(0.0, 1.0),
                y1: ((l.bounds.y1 - bounds.y0) / h).clamp(0.0, 1.0),
                uri: l.uri,
                dest_page: l.dest.map(|d| d.loc.page_number.max(0) as usize),
            })
            .collect();

        layouts.push(PdfPageLayout {
            aspect,
            words,
            links,
        });
    }
    Ok((total, layouts))
}

/// Renders a single PDF page directly in-memory via MuPDF into a BGRA `gpui::RenderImage`
/// at exact physical pixel width `target_width_px` (~3–6ms/page, zero disk I/O).
pub fn render_page_to_gpu_image(
    doc: &MuDocument,
    page_ix: usize,
    target_width_px: f32,
) -> Result<Arc<RenderImage>> {
    let page = doc
        .load_page(page_ix as i32)
        .map_err(|e| anyhow::anyhow!("MuPDF load_page({page_ix}) failed: {e}"))?;
    let bounds = page
        .bounds()
        .map_err(|e| anyhow::anyhow!("MuPDF page bounds failed: {e}"))?;
    let page_w_pts = (bounds.x1 - bounds.x0).max(1.0);
    let scale = (target_width_px / page_w_pts).clamp(0.5, 5.0);
    let matrix = Matrix::new_scale(scale, scale);
    let pixmap = page
        .to_pixmap(&matrix, &Colorspace::device_rgb(), true, true)
        .map_err(|e| anyhow::anyhow!("MuPDF to_pixmap failed: {e}"))?;
    let width = pixmap.width().max(1) as u32;
    let height = pixmap.height().max(1) as u32;
    let mut bgra = pixmap.samples().to_vec();
    // GPUI's RenderImage expects BGRA pixel order.
    for px_chunk in bgra.chunks_exact_mut(4) {
        px_chunk.swap(0, 2);
    }
    let img = RgbaImage::from_raw(width, height, bgra)
        .context("MuPDF pixmap buffer dimensions mismatch")?;
    Ok(Arc::new(RenderImage::new(vec![Frame::new(img)])))
}

/// Opens a PDF with MuPDF and streams rendered GPU `RenderImage` pages in memory.
pub fn stream_pdf_pages(
    pdf_path: &Path,
    from_page: usize,
    to_page: usize,
    target_width_px: f32,
    mut on_page: impl FnMut(usize, Arc<RenderImage>) -> bool,
) -> Result<()> {
    let doc = MuDocument::open(pdf_path)
        .map_err(|e| anyhow::anyhow!("MuPDF could not open PDF: {e}"))?;
    let total = doc
        .page_count()
        .map_err(|e| anyhow::anyhow!("MuPDF page_count failed: {e}"))?
        .max(0) as usize;
    let end = to_page.min(total);
    for ix in from_page..end {
        if let Ok(img) = render_page_to_gpu_image(&doc, ix, target_width_px)
            && !on_page(ix, img)
        {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_previewable_kinds_and_hits_words_and_links() {
        assert!(is_previewable("PDF"));
        assert!(is_previewable("PPTX"));
        assert!(is_previewable("DOCX"));
        assert!(!is_previewable("ZIP"));
        assert!(!is_previewable("HTML"));

        let layout = PdfPageLayout {
            aspect: 0.5625,
            words: vec![
                PdfWord {
                    x0: 0.1,
                    y0: 0.1,
                    x1: 0.25,
                    y1: 0.15,
                    text: "Hello".into(),
                },
                PdfWord {
                    x0: 0.3,
                    y0: 0.1,
                    x1: 0.45,
                    y1: 0.15,
                    text: "World".into(),
                },
            ],
            links: vec![PdfLink {
                x0: 0.1,
                y0: 0.2,
                x1: 0.5,
                y1: 0.25,
                uri: "https://example.com".into(),
                dest_page: None,
            }],
        };
        assert_eq!(layout.plain_text(), "Hello World");
        assert_eq!(layout.hit_word(0.15, 0.12), Some(0));
        assert_eq!(layout.hit_word(0.35, 0.12), Some(1));
        assert_eq!(
            layout.hit_link(0.2, 0.22).map(|l| l.uri.as_str()),
            Some("https://example.com")
        );
    }
}
