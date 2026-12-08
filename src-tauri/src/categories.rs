use std::collections::BTreeMap;

/// A destination bucket inside the watched folder. `id` is also the folder name on disk.
pub struct Category {
    pub id: &'static str,
    pub label: &'static str,
    pub color: &'static str,
    pub exts: &'static [&'static str],
}

pub const FOLDERS: &str = "Folders";
pub const OTHER: &str = "Other";
pub const INSTALLERS: &str = "Installers";

pub const CATEGORIES: &[Category] = &[
    Category { id: "PDFs", label: "PDFs", color: "#19a483", exts: &["pdf"] },
    Category {
        id: "Images",
        label: "Images",
        color: "#16a481",
        exts: &["png", "jpg", "jpeg", "jfif", "jpg_large", "heic", "heif", "webp", "gif", "tif", "tiff", "bmp", "avif", "ico"],
    },
    Category { id: "RAW Photos", label: "RAW Photos", color: "#d98607", exts: &["arw", "dng", "cr2", "cr3", "nef", "raf", "orf", "rw2"] },
    Category { id: "Photoshop", label: "Photoshop (PSD/PSB)", color: "#6f39ad", exts: &["psd", "psb"] },
    Category { id: "Vector", label: "Vector (AI/EPS/SVG)", color: "#226bb3", exts: &["ai", "eps", "svg"] },
    Category {
        id: "Design Files",
        label: "Design Files",
        color: "#4286f4",
        exts: &["fig", "sketch", "xd", "indd", "idml", "aep", "prproj", "blend", "c4d", "afdesign", "afphoto"],
    },
    Category {
        id: "Brushes & Presets",
        label: "Brushes & Presets",
        color: "#6f39ad",
        exts: &["abr", "atn", "xmp", "pat", "grd", "asl", "cube", "lrtemplate", "ffx"],
    },
    Category { id: "Fonts", label: "Fonts", color: "#4286f4", exts: &["ttf", "otf", "ttc", "woff", "woff2", "eot", "fnt"] },
    Category { id: "Videos", label: "Videos", color: "#d98607", exts: &["mp4", "mov", "m4v", "avi", "mkv", "webm", "wmv", "flv"] },
    Category { id: "Audio", label: "Audio", color: "#19a483", exts: &["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "aiff", "aif", "wma"] },
    Category { id: "Archives", label: "Archives", color: "#686373", exts: &["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "cpgz"] },
    Category { id: INSTALLERS, label: "Installers", color: "#226bb3", exts: &["dmg", "pkg", "mpkg", "app", "iso", "exe", "msi", "msix", "appx"] },
    Category { id: "Documents", label: "Documents", color: "#226bb3", exts: &["doc", "docx", "txt", "rtf", "pages", "odt", "md", "epub"] },
    Category { id: "Presentations", label: "Presentations", color: "#d98607", exts: &["ppt", "pptx", "key", "odp"] },
    Category { id: "Spreadsheets", label: "Spreadsheets", color: "#16a481", exts: &["xls", "xlsx", "csv", "numbers", "ods"] },
    Category { id: "3D & HDRI", label: "3D & HDRI", color: "#4286f4", exts: &["exr", "hdr", "obj", "fbx", "glb", "gltf", "stl", "usdz"] },
    Category {
        id: "Code",
        label: "Code",
        color: "#686373",
        exts: &["html", "css", "js", "jsx", "ts", "tsx", "json", "xml", "py", "swift", "sh", "yml", "yaml"],
    },
    Category { id: FOLDERS, label: "Folders", color: "#686373", exts: &[] },
    Category { id: OTHER, label: "Other", color: "#a39bac", exts: &[] },
];

pub fn is_category_folder(name: &str) -> bool {
    CATEGORIES.iter().any(|c| c.id.eq_ignore_ascii_case(name))
}

/// Category id for a file extension. User rules (ext → category id) win over the built-in table.
pub fn category_for_ext(ext: &str, custom: &BTreeMap<String, String>) -> &'static str {
    let ext = ext.to_lowercase();
    if let Some(id) = custom.get(&ext) {
        if let Some(c) = CATEGORIES.iter().find(|c| c.id == id) {
            return c.id;
        }
    }
    CATEGORIES
        .iter()
        .find(|c| c.exts.contains(&ext.as_str()))
        .map(|c| c.id)
        .unwrap_or(OTHER)
}

/// Folder name used when "split by format" is on, so near-identical formats share one folder.
pub fn format_folder(ext: &str) -> String {
    match ext.to_lowercase().as_str() {
        "jpeg" | "jfif" | "jpg_large" => "JPG".into(),
        "tiff" => "TIF".into(),
        "heif" => "HEIC".into(),
        "aif" => "AIFF".into(),
        "" => "NO EXTENSION".into(),
        other => other.to_uppercase(),
    }
}
