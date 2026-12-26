//! The format registry: what Gyre can read, what it can write, and which
//! engine does the work. Everything the UI offers is derived from this table.

use serde::{Deserialize, Serialize};

/// Top-level grouping, and the order the UI shows them in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    Image,
    Video,
    Audio,
    Document,
}

impl Category {
    pub const ALL: [Category; 4] = [
        Category::Image,
        Category::Video,
        Category::Audio,
        Category::Document,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Image => "Images",
            Category::Video => "Video",
            Category::Audio => "Audio",
            Category::Document => "Documents",
        }
    }
}

/// Which backend performs the conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    /// In-process, pure Rust (the `image` crate). No subprocess, no temp file.
    Native,
    /// Bundled `magick.exe` — the exotic formats `image` does not handle.
    Magick,
    /// Bundled `ffmpeg.exe`.
    Ffmpeg,
}

/// One file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    /// Canonical extension, lowercase, no dot. Doubles as the stable id.
    pub ext: &'static str,
    /// Extra extensions that mean the same format.
    pub aliases: &'static [&'static str],
    /// Shown in the UI.
    pub name: &'static str,
    pub category: Category,
    pub engine: Engine,
    pub can_read: bool,
    pub can_write: bool,
    /// Categories *other* than its own that may convert INTO this format.
    /// This is what makes "video to mp3" and "video to gif" fall out of the
    /// table rather than being special-cased in the UI.
    pub cross: &'static [Category],
    /// True when the format holds many frames; affects the options panel.
    pub animated: bool,
}

impl Format {
    /// True if `ext` (any case, leading dot optional) names this format.
    pub fn matches(&self, ext: &str) -> bool {
        let e = ext.trim_start_matches('.');
        self.ext.eq_ignore_ascii_case(e) || self.aliases.iter().any(|a| a.eq_ignore_ascii_case(e))
    }

    pub fn upper(&self) -> String {
        self.ext.to_ascii_uppercase()
    }

    /// A short human note for the format browser's rows.
    ///
    /// Kept as a `match` rather than a table column so the big `FORMATS` array
    /// stays readable and unannotated formats simply fall through to "". Only
    /// the ones worth a word are listed; the rest read fine on name alone.
    pub fn note(&self) -> &'static str {
        match self.ext {
            "png" => "Lossless, transparency",
            "jpg" => "Plays everywhere",
            "webp" => "Small, modern",
            "avif" => "Smallest, newest",
            "gif" => "Animated, 256 colours",
            "bmp" => "Uncompressed",
            "tiff" => "Print and scanning",
            "heic" => "Apple photos",
            "svg" => "Vector",
            "ico" => "Windows icons",
            "mp4" => "Plays everywhere",
            "mkv" => "Anything goes",
            "webm" => "Web video",
            "mov" => "Apple video",
            "avi" => "Legacy video",
            "mp3" => "Plays everywhere",
            "aac" => "Streaming standard",
            "flac" => "Lossless quality",
            "wav" => "Uncompressed",
            "ogg" => "Open format",
            "opus" => "Best per megabyte",
            "m4a" => "Apple, AAC",
            "pdf" => "Documents",
            _ => "",
        }
    }
}

// Compact constructors, so the table below stays readable.
const fn f(
    ext: &'static str,
    name: &'static str,
    category: Category,
    engine: Engine,
    can_read: bool,
    can_write: bool,
) -> Format {
    Format {
        ext,
        aliases: &[],
        name,
        category,
        engine,
        can_read,
        can_write,
        cross: &[],
        animated: false,
    }
}

const fn alias(mut fmt: Format, aliases: &'static [&'static str]) -> Format {
    fmt.aliases = aliases;
    fmt
}

const fn cross(mut fmt: Format, cats: &'static [Category]) -> Format {
    fmt.cross = cats;
    fmt
}

const fn anim(mut fmt: Format) -> Format {
    fmt.animated = true;
    fmt
}

use Category::{Audio, Document, Image, Video};
use Engine::{Ffmpeg, Magick, Native};

/// The registry. Order within a category is the order the UI lists them, so
/// the common targets sit at the top of every menu.
pub static FORMATS: &[Format] = &[
    // ---- Images: in-process, pure Rust --------------------------------
    cross(f("png", "PNG", Image, Native, true, true), &[Video, Document]),
    alias(
        cross(f("jpg", "JPEG", Image, Native, true, true), &[Video, Document]),
        &["jpeg", "jpe"],
    ),
    anim(cross(f("webp", "WebP", Image, Native, true, true), &[Video])),
    anim(cross(f("gif", "GIF", Image, Native, true, true), &[Video])),
    cross(f("avif", "AVIF", Image, Native, true, true), &[Video]),
    f("bmp", "Bitmap", Image, Native, true, true),
    alias(f("tiff", "TIFF", Image, Native, true, true), &["tif"]),
    f("ico", "Icon", Image, Native, true, true),
    f("qoi", "QOI", Image, Native, true, true),
    f("tga", "Targa", Image, Native, true, true),
    f("exr", "OpenEXR", Image, Native, true, true),
    f("hdr", "Radiance HDR", Image, Native, true, true),
    alias(
        f("pnm", "Netpbm", Image, Native, true, true),
        &["ppm", "pgm", "pbm"],
    ),
    f("dds", "DirectDraw Surface", Image, Native, true, false),
    // ---- Images: need ImageMagick -------------------------------------
    alias(f("heic", "HEIC", Image, Magick, true, true), &["heif"]),
    f("jxl", "JPEG XL", Image, Magick, true, true),
    f("psd", "Photoshop", Image, Magick, true, false),
    f("svg", "SVG", Image, Magick, true, false),
    f("eps", "PostScript", Image, Magick, true, true),
    f("xcf", "GIMP", Image, Magick, true, false),
    alias(
        f("cr2", "Canon RAW", Image, Magick, true, false),
        &["cr3", "crw"],
    ),
    f("nef", "Nikon RAW", Image, Magick, true, false),
    f("arw", "Sony RAW", Image, Magick, true, false),
    f("dng", "Adobe DNG", Image, Magick, true, false),
    f("raf", "Fujifilm RAW", Image, Magick, true, false),
    // ---- Video ---------------------------------------------------------
    f("mp4", "MP4 (H.264)", Video, Ffmpeg, true, true),
    f("mkv", "Matroska", Video, Ffmpeg, true, true),
    f("webm", "WebM (VP9)", Video, Ffmpeg, true, true),
    f("mov", "QuickTime", Video, Ffmpeg, true, true),
    f("avi", "AVI", Video, Ffmpeg, true, true),
    f("m4v", "M4V", Video, Ffmpeg, true, true),
    alias(f("mpg", "MPEG", Video, Ffmpeg, true, true), &["mpeg"]),
    f("wmv", "Windows Media", Video, Ffmpeg, true, true),
    f("flv", "Flash Video", Video, Ffmpeg, true, true),
    f("ts", "MPEG-TS", Video, Ffmpeg, true, true),
    f("ogv", "Ogg Video", Video, Ffmpeg, true, true),
    f("3gp", "3GPP", Video, Ffmpeg, true, true),
    // ---- Audio (cross-listed, so any video can be demuxed into them) ---
    cross(f("mp3", "MP3", Audio, Ffmpeg, true, true), &[Video]),
    cross(f("wav", "WAV", Audio, Ffmpeg, true, true), &[Video]),
    cross(f("flac", "FLAC", Audio, Ffmpeg, true, true), &[Video]),
    cross(f("m4a", "M4A (AAC)", Audio, Ffmpeg, true, true), &[Video]),
    cross(f("aac", "AAC", Audio, Ffmpeg, true, true), &[Video]),
    cross(f("ogg", "Ogg Vorbis", Audio, Ffmpeg, true, true), &[Video]),
    cross(f("opus", "Opus", Audio, Ffmpeg, true, true), &[Video]),
    cross(
        f("wma", "Windows Media Audio", Audio, Ffmpeg, true, true),
        &[Video],
    ),
    alias(
        cross(f("aiff", "AIFF", Audio, Ffmpeg, true, true), &[Video]),
        &["aif"],
    ),
    cross(f("ac3", "Dolby AC-3", Audio, Ffmpeg, true, true), &[Video]),
    // ---- Documents ------------------------------------------------------
    // PDF rasterises via Magick on read, and is writable from images.
    cross(f("pdf", "PDF", Document, Magick, true, true), &[Image]),
];

/// Look up a format by extension (case-insensitive, leading dot optional).
pub fn by_ext(ext: &str) -> Option<&'static Format> {
    FORMATS.iter().find(|f| f.matches(ext))
}

/// Look up the format of a path by its extension.
pub fn by_path(path: &std::path::Path) -> Option<&'static Format> {
    path.extension().and_then(|e| e.to_str()).and_then(by_ext)
}

/// Every format `src` can be converted into, in UI order.
///
/// A target qualifies when it is writable AND either shares the source
/// category or names that category in its `cross` list.
pub fn targets_for(src: &Format) -> Vec<&'static Format> {
    FORMATS
        .iter()
        .filter(|t| t.can_write)
        .filter(|t| t.ext != src.ext)
        .filter(|t| t.category == src.category || t.cross.contains(&src.category))
        .collect()
}

/// Targets grouped by category, skipping empty groups. Drives the cascading
/// "Convert to >" shell menu and the main window tabs.
///
/// The source's own category leads: right-clicking a video should offer video
/// formats first, not whatever happens to come first in the enum.
pub fn targets_grouped(src: &Format) -> Vec<(Category, Vec<&'static Format>)> {
    let targets = targets_for(src);
    let mut order: Vec<Category> = vec![src.category];
    order.extend(Category::ALL.iter().copied().filter(|c| *c != src.category));

    order
        .into_iter()
        .filter_map(|cat| {
            let group: Vec<_> = targets.iter().copied().filter(|t| t.category == cat).collect();
            (!group.is_empty()).then_some((cat, group))
        })
        .collect()
}

/// Targets that *every* source in `sources` can reach.
///
/// Dropping a mixed selection has to offer something that works for all of it,
/// not the union: offering PNG for a set containing an MP3 would produce a
/// menu entry that fails on half the files. Order follows the first source, so
/// the common formats stay at the front.
pub fn common_targets(sources: &[&'static Format]) -> Vec<&'static Format> {
    let mut iter = sources.iter();
    let Some(first) = iter.next() else {
        return Vec::new();
    };
    let mut common = targets_for(first);
    for src in iter {
        let theirs = targets_for(src);
        common.retain(|t| theirs.iter().any(|other| other.ext == t.ext));
    }
    common
}

/// Every format that can be converted INTO `target`, in UI order.
///
/// The mirror of [`targets_for`], and defined in terms of it so the two can
/// never disagree about whether a pair is convertible: a source qualifies
/// exactly when `target` appears among that source's own targets.
pub fn sources_for(target: &Format) -> Vec<&'static Format> {
    FORMATS
        .iter()
        .filter(|s| s.can_read)
        .filter(|s| targets_for(s).iter().any(|t| t.ext == target.ext))
        .collect()
}

/// Formats matching a predicate, grouped by category in UI order.
///
/// Backs the format browser: the "from" side lists everything readable, the
/// "to" side everything writable. Empty groups are dropped so the list has no
/// bare headings.
fn grouped_by(pred: impl Fn(&Format) -> bool) -> Vec<(Category, Vec<&'static Format>)> {
    Category::ALL
        .iter()
        .filter_map(|&cat| {
            let group: Vec<_> = FORMATS
                .iter()
                .filter(|f| f.category == cat && pred(f))
                .collect();
            (!group.is_empty()).then_some((cat, group))
        })
        .collect()
}

/// Every format Gyre can read, grouped by category. The "from" side of the
/// browser: pick one to see everything it converts into.
pub fn readable_grouped() -> Vec<(Category, Vec<&'static Format>)> {
    grouped_by(|f| f.can_read && !targets_for(f).is_empty())
}

/// Every format Gyre can write, grouped by category. The "to" side of the
/// browser: pick one to see everything that converts into it.
pub fn writable_grouped() -> Vec<(Category, Vec<&'static Format>)> {
    grouped_by(|f| f.can_write && !sources_for(f).is_empty())
}

/// True when Gyre can do anything at all with this path. The shell extension
/// calls this to decide whether to show its menu item.
pub fn is_supported(path: &std::path::Path) -> bool {
    by_path(path).is_some_and(|f| f.can_read && !targets_for(f).is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn extensions_are_unique_across_the_table() {
        let mut seen = std::collections::HashSet::new();
        for fmt in FORMATS {
            for e in std::iter::once(&fmt.ext).chain(fmt.aliases.iter()) {
                assert!(seen.insert(*e), "duplicate extension in registry: {e}");
            }
        }
    }

    #[test]
    fn aliases_resolve_to_the_canonical_format() {
        assert_eq!(by_ext("jpeg").unwrap().ext, "jpg");
        assert_eq!(by_ext(".JPG").unwrap().ext, "jpg");
        assert_eq!(by_ext("tif").unwrap().ext, "tiff");
        assert_eq!(by_ext("ppm").unwrap().ext, "pnm");
    }

    #[test]
    fn video_reaches_audio_and_gif_but_not_the_reverse() {
        let mp4 = by_ext("mp4").unwrap();
        let targets = targets_for(mp4);
        assert!(targets.iter().any(|t| t.ext == "mp3"), "mp4 should offer mp3");
        assert!(targets.iter().any(|t| t.ext == "gif"), "mp4 should offer gif");

        let mp3 = by_ext("mp3").unwrap();
        let from_audio = targets_for(mp3);
        assert!(
            !from_audio.iter().any(|t| t.ext == "mp4"),
            "audio must not offer video"
        );
        assert!(from_audio.iter().all(|t| t.category == Category::Audio));
    }

    #[test]
    fn read_only_formats_are_never_offered_as_targets() {
        for fmt in FORMATS {
            for t in targets_for(fmt) {
                assert!(
                    t.can_write,
                    "{} offered non-writable target {}",
                    fmt.ext, t.ext
                );
            }
        }
    }

    #[test]
    fn a_format_is_never_a_target_of_itself() {
        for fmt in FORMATS {
            assert!(
                targets_for(fmt).iter().all(|t| t.ext != fmt.ext),
                "{} targets itself",
                fmt.ext
            );
        }
    }

    #[test]
    fn support_check_follows_the_path_extension() {
        assert!(is_supported(Path::new(r"C:\x\photo.HEIC")));
        assert!(is_supported(Path::new("/tmp/clip.mkv")));
        assert!(!is_supported(Path::new("notes.xyz")));
        assert!(!is_supported(Path::new("no_extension")));
    }

    #[test]
    fn the_sources_own_category_is_offered_first() {
        let mp4 = by_ext("mp4").unwrap();
        let groups = targets_grouped(mp4);
        assert_eq!(
            groups[0].0,
            Category::Video,
            "a video should offer video targets before anything else"
        );

        let png = by_ext("png").unwrap();
        assert_eq!(targets_grouped(png)[0].0, Category::Image);

        // The remaining groups keep the canonical order behind the leader.
        let rest: Vec<_> = groups.iter().skip(1).map(|(c, _)| *c).collect();
        let mut expected = rest.clone();
        expected.sort_by_key(|c| Category::ALL.iter().position(|a| a == c));
        assert_eq!(rest, expected);
    }

    #[test]
    fn a_single_source_offers_exactly_its_own_targets() {
        let png = by_ext("png").unwrap();
        assert_eq!(common_targets(&[png]), targets_for(png));
    }

    #[test]
    fn a_mixed_selection_offers_only_what_suits_all_of_it() {
        let png = by_ext("png").unwrap();
        let mp4 = by_ext("mp4").unwrap();
        let common = common_targets(&[png, mp4]);

        assert!(!common.is_empty(), "these two do share targets");
        // Both can produce these.
        for ext in ["jpg", "webp", "gif"] {
            assert!(common.iter().any(|t| t.ext == ext), "{ext} should be offered");
        }
        // An image cannot become a video, so no video target may survive.
        assert!(
            !common.iter().any(|t| t.category == Category::Video),
            "a still image cannot become a video"
        );
        // PNG is excluded: it is the source of one of them.
        assert!(!common.iter().any(|t| t.ext == "png"));
    }

    #[test]
    fn a_selection_with_nothing_in_common_offers_nothing() {
        // Audio reaches only audio; a document reaches only documents.
        let mp3 = by_ext("mp3").unwrap();
        let pdf = by_ext("pdf").unwrap();
        assert!(common_targets(&[mp3, pdf]).is_empty());
    }

    #[test]
    fn an_empty_selection_offers_nothing() {
        assert!(common_targets(&[]).is_empty());
    }

    #[test]
    fn duplicated_sources_do_not_change_the_offer() {
        let png = by_ext("png").unwrap();
        assert_eq!(common_targets(&[png, png, png]), common_targets(&[png]));
    }

    #[test]
    fn every_category_has_at_least_one_writable_format() {
        for cat in Category::ALL {
            assert!(
                FORMATS.iter().any(|f| f.category == cat && f.can_write),
                "{cat:?} has no writable format"
            );
        }
    }

    #[test]
    fn sources_and_targets_are_two_views_of_the_same_edge() {
        // The whole point of defining one in terms of the other: if A lists B
        // as a target, B must list A as a source, and vice versa. A drift here
        // would show a conversion in one direction of the browser but not the
        // other.
        for src in FORMATS {
            for target in targets_for(src) {
                assert!(
                    sources_for(target).iter().any(|s| s.ext == src.ext),
                    "{} -> {} is a target but not a source",
                    src.ext,
                    target.ext
                );
            }
        }
    }

    #[test]
    fn what_makes_a_pdf_includes_images_but_not_audio() {
        let pdf = by_ext("pdf").unwrap();
        let sources = sources_for(pdf);
        assert!(sources.iter().any(|s| s.ext == "png"), "an image should make a PDF");
        assert!(
            !sources.iter().any(|s| s.category == Category::Audio),
            "audio cannot become a PDF"
        );
    }

    #[test]
    fn what_makes_an_mp3_is_audio_and_video_only() {
        let mp3 = by_ext("mp3").unwrap();
        let sources = sources_for(mp3);
        assert!(sources.iter().any(|s| s.ext == "mp4"), "a video should make an mp3");
        assert!(sources.iter().any(|s| s.ext == "wav"), "audio should make an mp3");
        assert!(
            sources
                .iter()
                .all(|s| matches!(s.category, Category::Audio | Category::Video)),
            "only audio and video can become audio"
        );
        assert!(!sources.iter().any(|s| s.ext == "mp3"), "mp3 is not a source of itself");
    }

    #[test]
    fn the_browser_lists_are_grouped_in_category_order() {
        for grouped in [readable_grouped(), writable_grouped()] {
            let order: Vec<_> = grouped.iter().map(|(c, _)| *c).collect();
            let mut sorted = order.clone();
            sorted.sort_by_key(|c| Category::ALL.iter().position(|a| a == c));
            assert_eq!(order, sorted, "categories out of order");
            for (_, group) in &grouped {
                assert!(!group.is_empty(), "an empty group leaked a bare heading");
            }
        }
    }

    #[test]
    fn every_readable_format_the_browser_shows_actually_converts() {
        // A "from" entry with nothing to offer would be a dead row.
        for (_, group) in readable_grouped() {
            for fmt in group {
                assert!(!targets_for(fmt).is_empty(), "{} converts to nothing", fmt.ext);
            }
        }
    }
}
