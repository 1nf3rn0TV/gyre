//! What kind of thing a file is, and what it can become.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Image,
    Gif,
    Video,
    Audio,
    Midi,
    Pdf,
    Doc,
    Slides,
    Sheet,
    Data,
    Code,
    Subs,
    Archive,
    Font,
    Model,
    Map,
    Cad,
    Folder,
    Other,
}

use Kind::*;

/// Extensions by kind. The first name of a group is the one Gyre writes.
const TABLE: &[(Kind, &str)] = &[
    (Gif, "gif"),
    (Image, "jpg jpeg jpe jfif png apng webp avif bmp dib tiff tif ico cur icns qoi tga exr hdr pnm ppm pgm pbm pam dds heic heif hif jxl jp2 j2k jpf jpx psd psb svg svgz eps ai xcf pcx wdp jxr hdp emf wmf livp insp kra ora clip"),
    (Image, "cr2 cr3 crw nef nrw arw srf sr2 dng raf orf rw2 pef srw x3f erf kdc dcr mrw 3fr mef mos iiq rwl"),
    (Video, "mp4 mkv webm mov avi m4v mpg mpeg m2v wmv asf flv f4v ts mts m2ts ogv 3gp 3g2 vob mxf divx dv y4m rm rmvb nut"),
    (Audio, "mp3 wav flac m4a aac ogg oga opus wma aiff aif aifc ac3 eac3 amr m4r m4b caf wv ape tta dsf dff dts mp2 au snd mka w64 spx gsm voc ra"),
    (Midi, "mid midi"),
    (Pdf, "pdf"),
    (Doc, "docx docm dotx doc odt ott rtf md markdown html htm xhtml mht mhtml txt log text epub fb2 mobi azw azw3 azw4 prc hwp hwpx eml msg pst ost ipynb rst tex org adoc textile wiki opml pages wps wpd xps oxps cbz cbr cb7 cbt"),
    (Slides, "pptx pptm potx ppsx ppt pps odp otp key"),
    (Sheet, "xlsx xlsm xlsb xls xlt ods ots csv tsv tab numbers"),
    (Data, "json jsonl ndjson yaml yml toml xml plist vcf ics ini"),
    (Code, "js mjs cjs css jsx tsx py rs c h cpp hpp cs java go rb php sh ps1 bat cmd lua sql kt swift glsl hlsl ino pde"),
    (Subs, "srt vtt ass ssa lrc sbv smi sub ttml dfxp"),
    (Archive, "zip 7z rar tar gz tgz bz2 tbz tbz2 xz txz zst tzst lzma lz4 iso cab jar war apk xpi crx nupkg whl vsix cpgz deb rpm msix appx img wim"),
    (Font, "ttf otf woff woff2 eot ttc otc"),
    (Model, "stl obj ply glb gltf 3mf off gcode gco nc ngc"),
    (Map, "geojson topojson kml kmz gpx shp"),
    (Cad, "dxf dwg gbr gtl gbl gto gbo gts gbs gko"),
];

pub fn kind_of(path: &Path) -> Kind {
    if path.is_dir() {
        return Folder;
    }
    let ext = ext_of(path);
    // TypeScript and MPEG transport streams share a name; a stream starts every packet with a G
    if ext == "ts" && std::fs::File::open(path).is_ok_and(|mut f| { let mut b = [0]; std::io::Read::read_exact(&mut f, &mut b).is_ok() && b[0] != b'G' }) {
        return Code;
    }
    kind_of_ext(&ext)
}

pub fn kind_of_ext(ext: &str) -> Kind {
    TABLE.iter().find(|(_, list)| list.split(' ').any(|e| e == ext)).map_or_else(|| crate::rare::kind(ext), |t| t.0)
}

/// Whether Gyre knows this extension without the module for rare formats.
fn own(ext: &str) -> bool {
    TABLE.iter().any(|(_, list)| list.split(' ').any(|e| e == ext))
}

/// Every extension Gyre knows by itself.
pub fn known() -> impl Iterator<Item = &'static str> {
    TABLE.iter().flat_map(|(_, list)| list.split(' '))
}

pub fn ext_of(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// The usual name of an extension: `jpeg` and `jpg` are one format.
pub fn usual(ext: &str) -> &str {
    match ext {
        "jpeg" | "jpe" | "jfif" => "jpg",
        "tif" => "tiff",
        "htm" | "xhtml" => "html",
        "markdown" => "md",
        "yml" => "yaml",
        "aif" | "aifc" => "aiff",
        "oga" => "ogg",
        "mpeg" => "mpg",
        "heif" | "hif" => "heic",
        "ppm" | "pgm" | "pbm" | "pam" => "pnm",
        "tgz" => "tar.gz",
        "ndjson" => "jsonl",
        "tab" => "tsv",
        "text" | "log" => "txt",
        e => e,
    }
}

/// How a format is written on a slice.
pub fn show(ext: &str) -> String {
    match ext {
        "webp" => "WebP".into(),
        "webm" => "WebM".into(),
        "md" => "Markdown".into(),
        "geojson" => "GeoJSON".into(),
        "opus" => "Opus".into(),
        "tar.gz" => "TAR.GZ".into(),
        "svg-trace" => "SVG".into(),
        e => e.to_uppercase(),
    }
}

/// Whether Gyre can do this on its own. An empty extension stands for something already open.
pub fn native(kind: Kind, ext: &str, target: &str) -> bool {
    if target == "rar" { return matches!(kind, Folder | Archive); }
    (ext.is_empty() || own(ext) || kind == Image) && targets(kind, ext).contains(&target)
}

/// Everything a file can be turned into: what Gyre does itself, then what the module for rare formats adds.
pub fn every(kind: Kind, ext: &str) -> Vec<&'static str> {
    let mut v = if own(ext) || kind == Image || kind == Folder { targets(kind, ext) } else { vec![] };
    if matches!(kind, Folder | Archive) && ext != "rar" && crate::archive::winrar().is_some() { v.insert(2.min(v.len()), "rar"); }
    for t in crate::rare::targets(ext) {
        // a table of settings as a picture, or any zip as a game addon, helps nobody
        let odd = matches!((kind, t), (Data | Code | Subs, "png" | "jpg") | (Archive, "gma" | "vpk" | "pak"));
        if !odd && !v.contains(&usual(t)) && usual(t) != usual(ext) { v.push(t); }
    }
    v
}

/// Everything Gyre does itself with a file of this kind, the usual ones first.
pub fn targets(kind: Kind, ext: &str) -> Vec<&'static str> {
    let list: &[&str] = match kind {
        Image => &["jpg", "png", "webp", "avif", "pdf", "gif", "ico", "svg", "heic", "tiff", "bmp", "jxl", "jp2", "tga", "icns", "qoi", "pnm", "exr", "hdr", "txt"],
        Gif => &["mp4", "webp", "apng", "webm", "mov", "avif", "mkv", "png", "jpg", "pdf"],
        Video => &["mp4", "webm", "gif", "mp3", "mov", "mkv", "wav", "avi", "webp", "apng", "m4a", "flac", "ogg", "opus", "aac", "wmv", "flv", "ts", "mpg", "ogv", "3gp", "m4v", "srt", "vtt", "txt", "jpg", "png"],
        Audio => &["mp3", "wav", "flac", "m4a", "ogg", "opus", "aac", "aiff", "wma", "ac3", "m4r", "mp2", "au", "caf", "wv", "amr", "mp4", "txt", "srt"],
        Midi => &["mp3", "wav", "flac", "ogg", "m4a"],
        Pdf => &["docx", "png", "jpg", "txt", "md", "html", "xlsx", "pptx", "epub", "svg", "tiff", "webp", "cbz", "csv", "odt", "rtf"],
        Doc => &["pdf", "docx", "md", "html", "txt", "odt", "rtf", "epub", "pptx", "fb2", "cbz", "png", "jpg", "zip", "xlsx", "csv"],
        Slides => &["pdf", "docx", "md", "html", "txt", "epub", "png", "jpg", "pptx", "odt"],
        Sheet => &["xlsx", "csv", "pdf", "json", "html", "tsv", "ods", "md", "yaml", "xml", "txt", "docx", "vcf", "ics"],
        Data => &["json", "yaml", "toml", "xml", "csv", "xlsx", "jsonl", "md", "html", "pdf", "vcf", "ics"],
        Code => &["pdf", "html", "txt", "docx", "md"],
        Subs => &["srt", "vtt", "ass", "lrc", "txt", "sbv", "ttml", "smi", "json"],
        Archive => &["zip", "7z", "tar.gz", "tar", "tar.xz", "tar.zst", "tar.bz2", "iso", "cbz"],
        Font => &["ttf", "otf", "woff2", "woff", "eot", "png", "svg"],
        Map => &["png", "svg"],
        Folder => &["zip", "7z", "tar.gz", "tar", "tar.xz", "tar.zst", "iso"],
        Model | Cad | Other => &[],
    };
    let own = usual(ext);
    let reads = |t: &str| match (kind, own, t) {
        (_, o, t) if o == t => false,
        // comics are pictures in a zip; everything else in this family is text
        (Doc, "cbz" | "cbr" | "cb7" | "cbt", t) => matches!(t, "pdf" | "cbz" | "epub" | "zip" | "txt"),
        (Doc, _, "cbz") => false,
        (Doc, "pst" | "ost" | "msg" | "eml", "zip") => true,
        (Doc, _, "zip") => false,
        (Doc, "opml" | "html" | "md" | "docx" | "odt" | "mhtml" | "epub", "xlsx" | "csv") => true,
        (Doc, _, "xlsx" | "csv") => false,
        (Doc, "pages" | "wps" | "wpd" | "xps" | "oxps", t) => t == "pdf",
        (Data, "vcf" | "ics" | "plist" | "ini", "toml") => false,
        (Data, o, "vcf") => matches!(o, "json" | "csv" | "xml"),
        (Data, o, "ics") => matches!(o, "json" | "csv" | "xml"),
        _ => true,
    };
    list.iter().copied().filter(|t| reads(t)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_extension_belongs_to_two_kinds() {
        let mut seen = std::collections::HashSet::new();
        for e in TABLE.iter().flat_map(|t| t.1.split(' ')) {
            assert!(seen.insert(e), "{e} is there twice");
        }
    }

    #[test]
    fn nothing_turns_into_itself() {
        for (k, list) in TABLE {
            for e in list.split(' ') {
                assert!(!targets(*k, e).contains(&usual(e)), "{e}");
            }
        }
        assert_eq!(kind_of(Path::new("A.JPeG")), Image);
        assert_eq!(targets(Image, "jpeg")[0], "png");
    }
}
