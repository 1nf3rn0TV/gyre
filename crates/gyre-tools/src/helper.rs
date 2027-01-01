//! Free programs and models Gyre can fetch when a tool needs one. Each file is checked against a fingerprint
//! written here, so what runs is what was looked at.

use crate::prefs::{self, Opt};
use crate::{net, Cx};
use anyhow::{anyhow, bail, Context, Result};
use gyre_engines::tools::{self, Tool};
use std::io::Read;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Helper {
    Ffmpeg,
    Rife,
    Upscale,
    Cutout,
    Repair,
    Whisper,
    Rare,
    Pandoc,
    Office,
    Calibre,
    Ghostscript,
    Tesseract,
    SevenZip,
    /// Pictures and films on NVIDIA cards.
    Cuda,
    /// Speech on NVIDIA cards.
    CudaSpeech,
    /// Films behind links.
    Links,
    /// Links that lead to this PC.
    Tunnel,
    /// Documents in another language.
    Translate,
    /// The same on NVIDIA cards.
    CudaTranslate,
}

/// Something is missing that Gyre can fetch. The app turns this into a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missing(pub Helper);
impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let i = self.0.info();
        write!(f, "This needs {}, a free {} MB download", i.name, self.0.left())
    }
}
impl std::error::Error for Missing {}

pub struct Info {
    pub name: &'static str,
    pub does: &'static str,
    /// What is fetched, in megabytes.
    pub mb: u32,
    pub home: &'static str,
    pub licence: &'static str,
    folder: &'static str,
    /// The file that shows it is there. Empty when there is nothing but models.
    main: &'static str,
    parts: &'static [Part],
    pub models: &'static [Model],
    /// The settings that go with it.
    pub opts: &'static [Opt],
}

/// What a helper has learned. One is in use at a time.
pub struct Model {
    pub id: &'static str,
    pub name: &'static str,
    pub says: &'static str,
    pub mb: u32,
    pub licence: &'static str,
    /// Its file in the folder of the helper.
    file: &'static str,
    parts: &'static [Part],
}

enum Part {
    /// url, fingerprint, name
    File(&'static str, &'static str, &'static str),
    /// An archive that is checked whole. What ends in the first name goes to the second.
    Whole(&'static str, &'static str, &'static [(&'static str, &'static str)]),
    /// A zip of which only a few files are fetched: name inside, name here, fingerprint.
    Some(&'static str, &'static [(&'static str, &'static str, &'static str)]),
    /// A program the module for rare formats fetches and checks itself.
    Engine(&'static str),
}

const X64: bool = cfg!(target_arch = "x86_64");

static FFMPEG: Info = Info {
    name: "FFmpeg",
    does: "Video, sound and moving pictures",
    mb: 32,
    home: "https://ffmpeg.org",
    licence: "GPL-3.0",
    folder: "ffmpeg",
    main: "ffmpeg.exe",
    parts: &[Part::Whole(
        "https://github.com/GyanD/codexffmpeg/releases/download/8.1.1/ffmpeg-8.1.1-essentials_build.7z",
        "23ad8969fbe701d44e6e7e2b97c5fae4a71224fc33a2560a9034e5110d029d15",
        &[("bin/ffmpeg.exe", "ffmpeg.exe"), ("bin/ffprobe.exe", "ffprobe.exe"), ("LICENSE", "LICENSE.txt")],
    )],
    models: &[],
    opts: prefs::VIDEO,
};
static RIFE: Info = Info {
    name: "RIFE",
    does: "Draws new frames in between, for smooth and slow motion",
    mb: 12,
    home: "https://github.com/nihui/rife-ncnn-vulkan",
    licence: "MIT",
    folder: "rife",
    main: "rife-ncnn-vulkan.exe",
    parts: &[Part::Some(
        "https://github.com/nihui/rife-ncnn-vulkan/releases/download/20221029/rife-ncnn-vulkan-20221029-windows.zip",
        &[
            ("rife-ncnn-vulkan-20221029-windows/LICENSE", "LICENSE.txt", "de18cbedb0c3b0d1eeb9ccac3988cdf69c21fa89039cd97dd8846cb68f661f81"),
            ("rife-ncnn-vulkan-20221029-windows/rife-v4.6/flownet.bin", "rife-v4.6/flownet.bin", "f334ed2260149ce0188a6dcf049844e8b0cdd912e01cbcfb63553157d2508958"),
            ("rife-ncnn-vulkan-20221029-windows/rife-v4.6/flownet.param", "rife-v4.6/flownet.param", "28df14d57a225725ee5386f52eba422488450d37c9f40800ed4f62e8ba846692"),
            ("rife-ncnn-vulkan-20221029-windows/vcomp140.dll", "vcomp140.dll", "54fe6b087528b33c2969143d811eb62f1bd49071d37de9db0745fc079764d698"),
            ("rife-ncnn-vulkan-20221029-windows/rife-ncnn-vulkan.exe", "rife-ncnn-vulkan.exe", "4b970319db2814c82b15fceed8193151560a676a9eb63f20d4877be77b98f44f"),
        ],
    )],
    models: &[],
    opts: prefs::SMOOTH,
};
const ESRGAN: &str = "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/realesrgan-ncnn-vulkan-20220424-windows.zip";
macro_rules! more {
    ($f:literal) => {
        concat!("https://raw.githubusercontent.com/upscayl/custom-models/4b6d2cfa59c7442af115dfc6e50fd8d7d40b96ef/models/", $f)
    };
}
static UPSCALE: Info = Info {
    name: "Real-ESRGAN",
    does: "Makes small pictures, GIFs and videos large and sharp, with the engine behind Upscayl",
    mb: 3,
    home: "https://github.com/xinntao/Real-ESRGAN",
    licence: "BSD-3-Clause",
    folder: "upscale",
    main: "realesrgan-ncnn-vulkan.exe",
    parts: &[Part::Some(
        ESRGAN,
        &[
            ("vcomp140.dll", "vcomp140.dll", "8f72ef2e483465444b2059fc6744d6cb22cd8d8a27f6fa56befd2a42dcd0f78b"),
            ("realesrgan-ncnn-vulkan.exe", "realesrgan-ncnn-vulkan.exe", "07e49f7cbb4ede01ae4dd4c399d3a7e5846e3d2085c3128eff881e55cb7b1a0c"),
        ],
    )],
    models: &[
        Model {
            id: "photo",
            name: "Photos",
            says: "The best all-rounder for real pictures",
            mb: 31,
            licence: "BSD-3-Clause",
            file: "models/realesrgan-x4plus.bin",
            parts: &[Part::Some(ESRGAN, &[
                ("models/realesrgan-x4plus.param", "models/realesrgan-x4plus.param", "35330ececcea33b6c397a72548e788d5d53becee4734c50b7fada36e89f10a86"),
                ("models/realesrgan-x4plus.bin", "models/realesrgan-x4plus.bin", "713ee713b0353afaa27976f0563a64a5043bd70b9bd8936c2e26e25ebcdbcddf"),
            ])],
        },
        Model {
            id: "drawing",
            name: "Drawings",
            says: "Clean lines for anime, logos and art",
            mb: 9,
            licence: "BSD-3-Clause",
            file: "models/realesrgan-x4plus-anime.bin",
            parts: &[Part::Some(ESRGAN, &[
                ("models/realesrgan-x4plus-anime.param", "models/realesrgan-x4plus-anime.param", "2b8fb6e0ae4d2d85704ca08c119a2f5ea40add4f2ecd512eb7f4cd44b6127ed4"),
                ("models/realesrgan-x4plus-anime.bin", "models/realesrgan-x4plus-anime.bin", "fe01c269cfd10cdef8e018ab66ebe750cf79c7af4d1f9c16c737e1295229bacc"),
            ])],
        },
        Model {
            id: "fast",
            name: "Fast",
            says: "Very quick. Used for GIFs and videos",
            mb: 4,
            licence: "BSD-3-Clause",
            file: "models/realesr-animevideov3-x4.bin",
            parts: &[Part::Some(ESRGAN, &[
                ("models/realesr-animevideov3-x2.bin", "models/realesr-animevideov3-x2.bin", "548a36f9c3f4ab8da56cd3b13badf23968bee207b396dad14d04b830e5f2ab2d"),
                ("models/realesr-animevideov3-x2.param", "models/realesr-animevideov3-x2.param", "b88ff4f00ebf019a7fdac17fdd45a7fd3665d37509efc5baf2e4da2e24420a04"),
                ("models/realesr-animevideov3-x3.bin", "models/realesr-animevideov3-x3.bin", "548a36f9c3f4ab8da56cd3b13badf23968bee207b396dad14d04b830e5f2ab2d"),
                ("models/realesr-animevideov3-x3.param", "models/realesr-animevideov3-x3.param", "d1a5755008791d09b57e3425fc9dd0bd26b00fdf79c606210bc0e693f8230881"),
                ("models/realesr-animevideov3-x4.param", "models/realesr-animevideov3-x4.param", "850a248e7c14c27e5bd8cf7265113a9441036a7db63963bb8aa5169d788a435e"),
                ("models/realesr-animevideov3-x4.bin", "models/realesr-animevideov3-x4.bin", "548a36f9c3f4ab8da56cd3b13badf23968bee207b396dad14d04b830e5f2ab2d"),
            ])],
        },
        Model {
            id: "light",
            name: "Light",
            says: "Any picture, on a PC without a strong graphics card",
            mb: 3,
            licence: "BSD-3-Clause",
            file: "models/RealESRGAN_General_x4_v3.bin",
            parts: &[
                Part::File(more!("RealESRGAN_General_x4_v3.param"), "22174924330297357434ad21ed0af7f4b820008d2a502b492754d130d4142714", "models/RealESRGAN_General_x4_v3.param"),
                Part::File(more!("RealESRGAN_General_x4_v3.bin"), "85ee266b632a765a725425ba6a5620c088c8aa2939a03063b2d83b3462724cc1", "models/RealESRGAN_General_x4_v3.bin"),
            ],
        },
        Model {
            id: "crisp",
            name: "Crisp",
            says: "4xNomos8kSC by Phhofm. Very fine detail in good photos",
            mb: 32,
            licence: "CC-BY-4.0",
            file: "models/4xNomos8kSC.bin",
            parts: &[
                Part::File(more!("4xNomos8kSC.param"), "4576ed5c2fc5fa250d3c3d585ef02248f26abdfc1867088078f501fe71e5d61e", "models/4xNomos8kSC.param"),
                Part::File(more!("4xNomos8kSC.bin"), "da16e3880d87b177b7c6b659bbd880f8a101b868eb9ebc08d69eaa6d3edc4517", "models/4xNomos8kSC.bin"),
            ],
        },
    ],
    opts: prefs::UPSCALE,
};
/// NVIDIA hands out its libraries as Python packages.
macro_rules! wheel {
    ($f:literal) => {
        concat!("https://files.pythonhosted.org/packages/", $f)
    };
}
macro_rules! rembg {
    ($f:literal) => {
        concat!("https://github.com/danielgatis/rembg/releases/download/v0.0.0/", $f)
    };
}
static CUTOUT: Info = Info {
    name: "Background remover",
    does: "Finds what is in front and takes the rest away. Nothing is sent anywhere",
    mb: 0,
    home: "https://github.com/danielgatis/rembg",
    licence: "MIT",
    folder: "cutout",
    main: "",
    parts: &[],
    models: &[
        Model {
            id: "general",
            name: "All-rounder",
            says: "IS-Net. Sharp edges on people, animals and things",
            mb: 171,
            licence: "Apache-2.0",
            file: "isnet-general-use.onnx",
            parts: &[Part::File(rembg!("isnet-general-use.onnx"), "60920e99c45464f2ba57bee2ad08c919a52bbf852739e96947fbb4358c0d964a", "isnet-general-use.onnx")],
        },
        Model {
            id: "fine",
            name: "Finest",
            says: "BiRefNet. For hard cases. Can take half a minute for one picture",
            mb: 214,
            licence: "MIT",
            file: "birefnet-lite.onnx",
            parts: &[Part::File(rembg!("BiRefNet-general-bb_swin_v1_tiny-epoch_232.onnx"), "5600024376f572a557870a5eb0afb1e5961636bef4e1e22132025467d0f03333", "birefnet-lite.onnx")],
        },
        Model {
            id: "people",
            name: "People",
            says: "U2-Net trained on people only",
            mb: 168,
            licence: "Apache-2.0",
            file: "u2net_human_seg.onnx",
            parts: &[Part::File(rembg!("u2net_human_seg.onnx"), "01eb6a29a5c4d8edb30b56adad9bb3a2a0535338e480724a213e0acfd2d1c73c", "u2net_human_seg.onnx")],
        },
        Model {
            id: "drawing",
            name: "Drawings",
            says: "IS-Net trained on anime characters",
            mb: 168,
            licence: "Apache-2.0",
            file: "isnet-anime.onnx",
            parts: &[Part::File(rembg!("isnet-anime.onnx"), "f15622d853e8260172812b657053460e20806f04b9e05147d49af7bed31a6e99", "isnet-anime.onnx")],
        },
        Model {
            id: "medium",
            name: "Medium",
            says: "Silueta. A smaller download that does well",
            mb: 43,
            licence: "Apache-2.0",
            file: "silueta.onnx",
            parts: &[Part::File(rembg!("silueta.onnx"), "75da6c8d2f8096ec743d071951be73b4a8bc7b3e51d9a6625d63644f90ffeedb", "silueta.onnx")],
        },
        Model {
            id: "small",
            name: "Small",
            says: "U2-Net. Tiny and quick, with softer edges",
            mb: 5,
            licence: "Apache-2.0",
            file: "u2netp.onnx",
            parts: &[Part::File(rembg!("u2netp.onnx"), "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8", "u2netp.onnx")],
        },
    ],
    opts: prefs::CUTOUT,
};
macro_rules! ggml {
    ($f:literal) => {
        concat!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/", $f)
    };
}
static WHISPER: Info = Info {
    name: "Whisper",
    does: "Writes down what is said, in almost any language",
    mb: 9,
    home: "https://github.com/ggml-org/whisper.cpp",
    licence: "MIT",
    folder: "whisper",
    main: "whisper-cli.exe",
    parts: &[if X64 {
        Part::Whole("https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip", "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b", WHISPER_FILES)
    } else {
        Part::Whole("https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-arm64.zip", "4e522946827dcbc517d3cd7ee8d6cfe760e8143076924ac8513622694aa3ccfd", WHISPER_FILES)
    }],
    models: &[
        Model {
            id: "small",
            name: "Good",
            says: "The right choice for most PCs",
            mb: 181,
            licence: "MIT",
            file: "ggml-small-q5_1.bin",
            parts: &[Part::File(ggml!("ggml-small-q5_1.bin"), "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb", "ggml-small-q5_1.bin")],
        },
        Model {
            id: "turbo",
            name: "Best",
            says: "Large v3 turbo. Fewest mistakes, needs a strong PC",
            mb: 547,
            licence: "MIT",
            file: "ggml-large-v3-turbo-q5_0.bin",
            parts: &[Part::File(ggml!("ggml-large-v3-turbo-q5_0.bin"), "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2", "ggml-large-v3-turbo-q5_0.bin")],
        },
        Model {
            id: "base",
            name: "Quick",
            says: "Fast, for clear speech",
            mb: 57,
            licence: "MIT",
            file: "ggml-base-q5_1.bin",
            parts: &[Part::File(ggml!("ggml-base-q5_1.bin"), "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898", "ggml-base-q5_1.bin")],
        },
    ],
    opts: prefs::SPEECH,
};
/// `*` takes every file of that kind.
const WHISPER_FILES: &[(&str, &str)] = &[("*.dll", ""), ("whisper-cli.exe", "whisper-cli.exe")];
static PANDOC: Info = Info {
    name: "Pandoc",
    does: "Rare kinds of documents",
    mb: 44,
    home: "https://pandoc.org",
    licence: "GPL-2.0",
    folder: "pandoc",
    main: "pandoc.exe",
    parts: &[Part::Whole(
        "https://github.com/jgm/pandoc/releases/download/3.15/pandoc-3.15-windows-x86_64.zip",
        "e2a4ef90759932b574f4e4afcf624b7f8b9b14cbba8744e86266a9096d351247",
        &[("COPYRIGHT.txt", "COPYRIGHT.txt"), ("pandoc.exe", "pandoc.exe")],
    )],
    models: &[],
    opts: &[],
};

static RARE: Info = Info {
    name: "Rare formats",
    does: "More than 300 further kinds of files: 3D models, maps, CAD, embroidery, game archives, old office files",
    mb: if X64 { 171 } else { 155 },
    home: "https://github.com/KnifeLemon/Filee",
    licence: "MIT",
    folder: "filee",
    main: "filee-cli.exe",
    parts: &[if X64 {
        Part::Whole("https://github.com/KnifeLemon/Filee/releases/download/v2.8.0/Filee-2.8.0-win-Portable.zip", "e065718e82a939eb547234567bcb9ded4016a3e9204d7c801c553403f8d625f4", EVERYTHING)
    } else {
        Part::Whole("https://github.com/KnifeLemon/Filee/releases/download/v2.8.0/Filee-2.8.0-win-arm64-Portable.zip", "27a14ab0b398068ac3ef118398e4d9e2560f3cd01f3937c1b9507f7b3dcb5782", EVERYTHING)
    }],
    models: &[],
    opts: &[],
};
const EVERYTHING: &[(&str, &str)] = &[("**", "")];
/// Programs that come through the module for rare formats.
macro_rules! engine {
    ($name:ident, $id:literal, $folder:literal, $title:literal, $does:literal, $mb:literal, $home:literal, $licence:literal) => {
        static $name: Info = Info { name: $title, does: $does, mb: $mb, home: $home, licence: $licence, folder: $folder, main: "", parts: &[Part::Engine($id)], models: &[], opts: &[] };
    };
}
engine!(OFFICE, "libreoffice", "filee/data/engines/libreoffice", "LibreOffice", "Old Word, Excel and PowerPoint files, Pages, Numbers, Keynote, Visio and Publisher, without Microsoft Office", 422, "https://www.libreoffice.org", "MPL-2.0");
engine!(CALIBRE, "calibre", "filee/data/engines/calibre", "Calibre", "Books for Kindle and other readers", 296, "https://calibre-ebook.com", "GPL-3.0");
engine!(GHOSTSCRIPT, "ghostscript", "filee/data/engines/ghostscript", "Ghostscript", "EPS and PostScript drawings", 19, "https://www.ghostscript.com", "AGPL-3.0");
engine!(TESSERACT, "tesseract", "filee/data/engines/tesseract", "Tesseract", "Reads subtitles that are pictures, from Blu-ray and DVD", 50, "https://github.com/tesseract-ocr/tesseract", "Apache-2.0");
static SEVENZIP: Info = Info {
    name: "7-Zip",
    does: "Rare archives: DMG, WIM, MSI, LZH, ARJ, split and locked RAR files",
    mb: 2,
    home: "https://www.7-zip.org",
    licence: "LGPL-2.1, with the unRAR restriction",
    folder: "7zip",
    main: "7z.exe",
    parts: &[if X64 {
        Part::Whole("https://github.com/ip7z/7zip/releases/download/26.06/7z2606-x64.exe", "9b697f65ecc2d9b0152f5ee96d72dde522a7827690349d9307935dacf40f42ec", SEVEN_FILES)
    } else {
        Part::Whole("https://github.com/ip7z/7zip/releases/download/26.06/7z2606-arm64.exe", "036a00d478ef81f4b4b85fb37b0f934d558341f3f51aa7d36d2a26454740e625", SEVEN_FILES)
    }],
    models: &[],
    opts: &[],
};
static LINKS: Info = Info {
    name: "yt-dlp",
    does: "Saves films and sounds from YouTube and more than a thousand other sites, and plays them in a small window on top of everything",
    mb: 68,
    home: "https://github.com/yt-dlp/yt-dlp",
    licence: "Unlicense, with parts under GPL-3.0",
    folder: "links",
    main: "yt-dlp.exe",
    parts: &[
        Part::File(
            if X64 { "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe" } else { "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_arm64.exe" },
            if X64 { "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6" } else { "3d672ebda85418e572033f6239c9f93f1c93b0db4f85460a84e62333e3e2a229" },
            "yt-dlp.exe",
        ),
        // some sites hide the address behind a script; Deno runs it without letting it near any file
        Part::Whole(
            if X64 { "https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-pc-windows-msvc.zip" } else { "https://github.com/denoland/deno/releases/download/v2.9.10/deno-aarch64-pc-windows-msvc.zip" },
            if X64 { "a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d" } else { "e596785f62cff5b634258f31b09bb13dc4ed5d545e8a6daad387d48821ca009f" },
            &[("deno.exe", "deno.exe")],
        ),
        Part::File("https://raw.githubusercontent.com/yt-dlp/yt-dlp/2026.12.12/LICENSE", "7e12e5df4bae12cb21581ba157ced20e1986a0508dd10d0e8a4ab9a4cf94e85c", "LICENSE.txt"),
        Part::File("https://raw.githubusercontent.com/yt-dlp/yt-dlp/2026.12.12/THIRD_PARTY_LICENSES.txt", "510233b06ab5222b087d3384ac82ee3f369fde9991fb71e08175d88b72383584", "THIRD_PARTY_LICENSES.txt"),
        Part::File("https://raw.githubusercontent.com/denoland/deno/v2.9.10/LICENSE.md", "f62497fffecc0852960c8d3e6934b9db86d16396e9b604072e923892cae3a588", "Deno LICENSE.txt"),
    ],
    models: &[],
    opts: prefs::LINKS,
};
static TUNNEL: Info = Info {
    name: "cloudflared",
    does: "Makes a link to files on this PC that opens anywhere. Nothing is uploaded, and the link ends when you close its window",
    mb: 54,
    home: "https://github.com/cloudflare/cloudflared",
    licence: "Apache-2.0",
    folder: "tunnel",
    main: "cloudflared.exe",
    parts: &[
        // there is no own one for ARM, Windows runs this one there as well
        Part::File("https://github.com/cloudflare/cloudflared/releases/download/2026.12.2/cloudflared-windows-amd64.exe", "6957105acaf646bd45a85f651057bde93738a7124dc41d6324f8abfe530a7264", "cloudflared.exe"),
        Part::File("https://raw.githubusercontent.com/cloudflare/cloudflared/2026.12.2/LICENSE", "58d1e17ffe5109a7ae296caafcadfdbe6a7d176f0bc4ab01e12a689b0499d8bd", "LICENSE.txt"),
    ],
    models: &[],
    opts: &[],
};
const SEVEN_FILES: &[(&str, &str)] = &[("7z.exe", "7z.exe"), ("7z.dll", "7z.dll"), ("License.txt", "License.txt")];

static REPAIR: Info = Info {
    name: "LaMa",
    does: "Rebuild the background under a brushed area or a selected subject on this PC",
    mb: 216,
    home: "https://huggingface.co/sapienkit/LaMa-ONNX",
    licence: "Apache-2.0, MIT",
    folder: "repair",
    main: "lama_fp32.onnx",
    parts: &[
        Part::Some("https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/1.23.2/microsoft.ml.onnxruntime.1.23.2.nupkg", &[
            ("LICENSE", "LICENSE.txt", "c250d6278f0b47a6439fb7592b08b58a55eb9f535aa49a1db63211c3f982b674"),
            ("ThirdPartyNotices.txt", "ThirdPartyNotices.txt", "e00f828e0a33de591a355ae6606d2625f5758da7d2c844db7821c9dd3e3647b6"),
            if X64 { ("runtimes/win-x64/native/onnxruntime.dll", "onnxruntime.dll", "dec964ab1ee36cc9b0ae247d13b376627992fc57dec0454354017ab8fd84f1ea") }
            else { ("runtimes/win-arm64/native/onnxruntime.dll", "onnxruntime.dll", "99a11bb077f723a81d100fd98099f332e4178bbb7025ac10fd40699a0b82c2f0") },
        ]),
        Part::File("https://huggingface.co/sapienkit/LaMa-ONNX/resolve/0153b00d76c01058d825296ee162b46ff75ce05d/lama_fp32.onnx",
            "1faef5301d78db7dda502fe59966957ec4b79dd64e16f03ed96913c7a4eb68d6", "lama_fp32.onnx"),
    ],
    models: &[],
    opts: &[],
};

static CUDA: Info = Info {
    name: "ONNX Runtime with CUDA",
    does: "Runs smooth motion, upscale and the background remover on CUDA. They use your NVIDIA card without it as well, so take it when you do a lot of films",
    mb: 1465,
    home: "https://onnxruntime.ai",
    licence: "MIT, and NVIDIA's own for its libraries",
    folder: "cuda",
    main: "onnxruntime.dll",
    parts: &[
        Part::Some(wheel!("45/a1/a17fade6567c57452cfc8f967a40d1035bb9301db52f27808167fbb2be2f/nvidia_cublas_cu12-12.9.1.4-py3-none-win_amd64.whl"), &[
            ("nvidia_cublas_cu12-12.9.1.4.dist-info/licenses/License.txt", "CUDA licence.txt", "ad6f5853fba0ca0d159d0f58d49ae49830c2f8c93f7a92648b9ce90adb4c6ccd"),
            ("nvidia/cublas/bin/cublas64_12.dll", "cublas64_12.dll", "90052a83efd1b57a8e3616a6590b335855f81b814a4f16eecb7b5bf6d1b1d4eb"),
            ("nvidia/cublas/bin/cublasLt64_12.dll", "cublasLt64_12.dll", "c3a05ea244c937314afec09f87b91f814c7e27977681f6c67eb51bb06ced3a4a"),
        ]),
        Part::Some(wheel!("3e/fe/ed733d2337cdde5af83f6520778c90d5fe6bd5e5cbca16e368e8392ae5f8/nvidia_cudnn_cu12-9.29.0.40-py3-none-win_amd64.whl"), &[
            ("nvidia_cudnn_cu12-9.29.0.40.dist-info/licenses/LICENSE", "cuDNN licence.txt", "295a1b7118d3417f5d6a943e5f87b59e2a0631fb277129c3b15dee6248adc7cf"),
            ("nvidia/cudnn/bin/cudnn64_9.dll", "cudnn64_9.dll", "668200996003bba8806f55b02874f89950649b14e4a502a133831ce79c5c8214"),
            ("nvidia/cudnn/bin/cudnn_adv64_9.dll", "cudnn_adv64_9.dll", "db7a08fa82c9b3aba9635b4b555d76a5424f5c6534596bca431ff7b39a330946"),
            ("nvidia/cudnn/bin/cudnn_cnn64_9.dll", "cudnn_cnn64_9.dll", "1b139b84a9bd2b350e6d3d60bd43b76240e93cbc3b652110f3a920861761442d"),
            ("nvidia/cudnn/bin/cudnn_engines_precompiled64_9.dll", "cudnn_engines_precompiled64_9.dll", "270cb1f0bb787bd7983589200576748d8996b18bb88c4b59a8dbb26d1c98b3c1"),
            ("nvidia/cudnn/bin/cudnn_engines_runtime_compiled64_9.dll", "cudnn_engines_runtime_compiled64_9.dll", "81b59fa9703958363566af2dc285749479cc1eea297d85b6dbae2fe7855164a5"),
            ("nvidia/cudnn/bin/cudnn_engines_tensor_ir64_9.dll", "cudnn_engines_tensor_ir64_9.dll", "15b7100dd303a31d162c48b2a2f4b785044635853fc32f32f656e49338d93ebc"),
            ("nvidia/cudnn/bin/cudnn_ext64_9.dll", "cudnn_ext64_9.dll", "ca3e124f685d7a75411122bd1d7b152a8503edc7fe8f3e35df805597904a0912"),
            ("nvidia/cudnn/bin/cudnn_graph64_9.dll", "cudnn_graph64_9.dll", "45cce1360a8bb7d710fda82d535d63f5f8ee69e0e3a958f955a73dbae06e01f4"),
            ("nvidia/cudnn/bin/cudnn_heuristic64_9.dll", "cudnn_heuristic64_9.dll", "332aaa33ed50034ed5f18d72aee4e035b26307910afa478eb0ec989207b6ee5d"),
            ("nvidia/cudnn/bin/cudnn_ops64_9.dll", "cudnn_ops64_9.dll", "1c1911dd7c4489a288cfcc3ac3dbb36e86ac573e446008e65c3d692401ee1b3d"),
        ]),
        Part::Some(wheel!("20/ee/29955203338515b940bd4f60ffdbc073428f25ef9bfbce44c9a066aedc5c/nvidia_cufft_cu12-11.4.1.4-py3-none-win_amd64.whl"), &[("nvidia/cufft/bin/cufft64_11.dll", "cufft64_11.dll", "5b90655ca9cdf5d91cbdf2c72b995ec937eed0aef2d6954370c711b45c929b35")]),
        Part::Some(wheel!("59/df/e7c3a360be4f7b93cee39271b792669baeb3846c58a4df6dfcf187a7ffab/nvidia_cuda_runtime_cu12-12.9.79-py3-none-win_amd64.whl"), &[("nvidia/cuda_runtime/bin/cudart64_12.dll", "cudart64_12.dll", "760c38928bbe5759f7b31ed6692599eb7ec83cedd5702e84c2b72028a89837e1")]),
        Part::Some("https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime.gpu.windows/1.23.2/microsoft.ml.onnxruntime.gpu.windows.1.23.2.nupkg", &[
            ("LICENSE", "LICENSE.txt", "c250d6278f0b47a6439fb7592b08b58a55eb9f535aa49a1db63211c3f982b674"),
            ("ThirdPartyNotices.txt", "ThirdPartyNotices.txt", "e00f828e0a33de591a355ae6606d2625f5758da7d2c844db7821c9dd3e3647b6"),
            ("runtimes/win-x64/native/onnxruntime_providers_cuda.dll", "onnxruntime_providers_cuda.dll", "cfbc1a2695c0a8ece2a9ab353ceacdab6c1e8b6dee49c754c2aef20963f41c82"),
            ("runtimes/win-x64/native/onnxruntime_providers_shared.dll", "onnxruntime_providers_shared.dll", "00c2b097fd23ead95b202b6be5754db5522f668466935f79a0cd170d8feed712"),
            ("runtimes/win-x64/native/onnxruntime.dll", "onnxruntime.dll", "c6025322130f27a72dca766fd006d9dd0617b74e576e70f4c8c30978f9cda82c"),
        ]),
    ],
    models: &[],
    opts: &[],
};
macro_rules! llama {
    ($f:literal) => {
        concat!("https://github.com/ggml-org/llama.cpp/releases/download/b13368/", $f)
    };
}
macro_rules! hy {
    ($f:literal) => {
        concat!("https://huggingface.co/tencent/", $f)
    };
}
const LLAMA_FILES: &[(&str, &str)] = &[("*.dll", ""), ("llama-server.exe", "llama-server.exe")];
static TRANSLATE: Info = Info {
    name: "Hy-MT3",
    does: "Puts documents, web pages, tables and subtitles into a hundred languages. Nothing leaves this PC",
    mb: if X64 { 30 } else { 19 },
    home: "https://huggingface.co/tencent/Hy-MT3-1.8B",
    licence: "MIT and Apache-2.0",
    folder: "translate",
    main: "llama-server.exe",
    parts: &[if X64 {
        Part::Whole(llama!("llama-b13368-bin-win-vulkan-x64.zip"), "77549767d85ad0fa04d8c5823394baad7b24ee032e2f444b065c65d51e125a07", LLAMA_FILES)
    } else {
        Part::Whole(llama!("llama-b13368-bin-win-vulkan-arm64.zip"), "2ec662c8493b390b331fd7ac5162a7841f8c41555422f30767326817c0947400", LLAMA_FILES)
    }],
    models: &[
        Model {
            id: "small",
            name: "Good",
            says: "The right choice for most PCs",
            mb: 1286,
            licence: "Apache-2.0",
            file: "Hy-MT3-1.8B-Q4_K_M.gguf",
            parts: &[Part::File(hy!("Hy-MT3-1.8B-GGUF/resolve/02969629feae5b30a9c084179517a5de188f8862/Hy-MT3-1.8B-Q4_K_M.gguf"), "bae6e591103654ff43ef0de7d1492f6e6df1f955505f6bb2cc52e86fc399a942", "Hy-MT3-1.8B-Q4_K_M.gguf")],
        },
        Model {
            id: "large",
            name: "Best",
            says: "Finer wording, for a graphics card with 8 GB or more",
            mb: 4908,
            licence: "Apache-2.0",
            file: "Hy-MT3-7B-Q4_K_M.gguf",
            parts: &[Part::File(hy!("Hy-MT3-7B-GGUF/resolve/4447cb3fa166b0a9b7219fe942a7fa979ac46423/Hy-MT3-7B-Q4_K_M.gguf"), "e08a5098918c6615e1a84fbe714637237bfdc832e17761bdde4bb65878eb17c9", "Hy-MT3-7B-Q4_K_M.gguf")],
        },
    ],
    opts: prefs::TRANSLATE,
};
static CUDA_TRANSLATE: Info = Info {
    name: "llama.cpp with CUDA",
    does: "Runs translation on CUDA. It uses your NVIDIA card without it as well, so take it for long books",
    mb: 745,
    home: "https://github.com/ggml-org/llama.cpp",
    licence: "MIT, and NVIDIA's own for its libraries",
    folder: "cuda-translate",
    main: "llama-server.exe",
    parts: &[
        Part::Whole(llama!("llama-b13368-bin-win-cuda-12.4-x64.zip"), "3295675782a69300436556f588fc56c3bd09200c6c9a259aca1114c0bcd56654", LLAMA_FILES),
        Part::Whole(llama!("cudart-llama-bin-win-cuda-12.4-x64.zip"), "8c79a9b226de4b3cacfd1f83d24f962d0773be79f1e7b75c6af4ded7e32ae1d6", &[("*.dll", "")]),
    ],
    models: &[],
    opts: &[],
};
/// Microsoft's C++ libraries, signed by Microsoft. A fresh Windows has none, and some of these programs do not start
/// without them. They lie beside the program that needs them, so nothing in Windows is changed.
static RUNTIME: Part = if X64 {
    Part::Some(wheel!("98/33/be9ef68901200813fc174a06758b4ae48ca4eb58fa783280dd879d5fd048/msvc_runtime-14.51.36231-cp312-cp312-win_amd64.whl"), &[
        ("msvc_runtime-14.51.36231.data/data/msvcp140.dll", "msvcp140.dll", "7c26614e1d733892c2deac7e245ce115504b1d80592dd0a01b08e3e5a55f89ca"),
        ("msvc_runtime-14.51.36231.data/data/msvcp140_1.dll", "msvcp140_1.dll", "206c931bf90fdad8816de3b5e2ef80b2bcaa9406c89ecc05fe6fddffe251e982"),
        ("msvc_runtime-14.51.36231.data/data/vcomp140.dll", "vcomp140.dll", "95d4ce4a6802d1e18b5e0e1722cc30ea72ca7e033f83828f05c0b7b993fe7cbf"),
        ("msvc_runtime-14.51.36231.data/data/Scripts/vcruntime140.dll", "vcruntime140.dll", "d1f4225df2cd877dbf130d5668a021dce3f94118455ff5ec952061c30afc9ce7"),
        ("msvc_runtime-14.51.36231.data/data/Scripts/vcruntime140_1.dll", "vcruntime140_1.dll", "a7146c08f89fe5b04541ab507cdb59ff7b44534d4ba3c668a426c6450a03434e"),
    ])
} else {
    Part::Some(wheel!("c3/45/040bef8f1c3e0e8ec10f7a3fae802bc9f14892201e579734ae04b8f85155/msvc_runtime-14.51.36231-cp312-cp312-win_arm64.whl"), &[
        ("msvc_runtime-14.51.36231.data/data/msvcp140.dll", "msvcp140.dll", "167ceac85c2d726c4cd9e39b8881fafdc6de1520c0e67c4f6b271235f9d2a6c5"),
        ("msvc_runtime-14.51.36231.data/data/msvcp140_1.dll", "msvcp140_1.dll", "c7713c2061b29d24de4874923522ada0815cfca80d09265c181e81d16c7c42d6"),
        ("msvc_runtime-14.51.36231.data/data/vcomp140.dll", "vcomp140.dll", "c52d152f08e6224d90c235d2120e82742677406037fe641b758e2c4b14940c76"),
        ("msvc_runtime-14.51.36231.data/data/Scripts/vcruntime140.dll", "vcruntime140.dll", "3c56f4167e2b3d8e6338497731e6aae8cd7ec46bd6789f9423a8d9cf9a630310"),
        ("msvc_runtime-14.51.36231.data/data/Scripts/vcruntime140_1.dll", "vcruntime140_1.dll", "60c70e34e2e156f8bd214b92c2125c252e17d86ac8a25799ea1a4ecabde1d97c"),
    ])
};
/// The oldest of these libraries that the programs were made for.
const RUNTIME_SINCE: (u16, u16) = (14, 50);

/// Whether Windows brings them itself, and new enough.
fn has_runtime() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| {
        let at = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:/Windows".into())).join("System32");
        files(std::slice::from_ref(&RUNTIME)).iter().all(|f| crate::win::version(&at.join(f)).is_some_and(|v| v >= RUNTIME_SINCE))
    })
}

static CUDA_SPEECH: Info = Info {
    name: "Whisper with CUDA",
    does: "Runs speech to text on your NVIDIA card instead of the processor, which is many times faster",
    mb: 701,
    home: "https://github.com/ggml-org/whisper.cpp",
    licence: "MIT, and NVIDIA's own for its libraries",
    folder: "cuda-speech",
    main: "whisper-cli.exe",
    parts: &[Part::Whole("https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-win-cuda-12.4.0-x64.zip", "34f872ce724ca1ff0a4afca481853e5ee74250f8cb22153e499f953562846039", &[
        ("whisper-cli.exe", "whisper-cli.exe"), ("whisper.dll", "whisper.dll"), ("ggml.dll", "ggml.dll"), ("ggml-base.dll", "ggml-base.dll"), ("ggml-cuda.dll", "ggml-cuda.dll"),
        ("ggml-cpu-alderlake.dll", "ggml-cpu-alderlake.dll"), ("ggml-cpu-cannonlake.dll", "ggml-cpu-cannonlake.dll"), ("ggml-cpu-cascadelake.dll", "ggml-cpu-cascadelake.dll"), ("ggml-cpu-haswell.dll", "ggml-cpu-haswell.dll"), ("ggml-cpu-icelake.dll", "ggml-cpu-icelake.dll"), ("ggml-cpu-sandybridge.dll", "ggml-cpu-sandybridge.dll"), ("ggml-cpu-skylakex.dll", "ggml-cpu-skylakex.dll"), ("ggml-cpu-sse42.dll", "ggml-cpu-sse42.dll"), ("ggml-cpu-x64.dll", "ggml-cpu-x64.dll"),
        ("cublas64_12.dll", "cublas64_12.dll"), ("cublasLt64_12.dll", "cublasLt64_12.dll"), ("cudart64_12.dll", "cudart64_12.dll"),
    ])],
    models: &[],
    opts: &[],
};

impl Helper {
    pub const ALL: [Helper; 19] = [Helper::Ffmpeg, Helper::Rife, Helper::Upscale, Helper::Cutout, Helper::Repair, Helper::Whisper, Helper::Translate, Helper::Rare, Helper::Pandoc, Helper::Office, Helper::Calibre, Helper::Ghostscript, Helper::Tesseract, Helper::SevenZip, Helper::Links, Helper::Tunnel, Helper::Cuda, Helper::CudaSpeech, Helper::CudaTranslate];

    pub fn info(self) -> &'static Info {
        match self {
            Helper::Ffmpeg => &FFMPEG,
            Helper::Rife => &RIFE,
            Helper::Upscale => &UPSCALE,
            Helper::Cutout => &CUTOUT,
            Helper::Repair => &REPAIR,
            Helper::Whisper => &WHISPER,
            Helper::Rare => &RARE,
            Helper::Pandoc => &PANDOC,
            Helper::Office => &OFFICE,
            Helper::Calibre => &CALIBRE,
            Helper::Ghostscript => &GHOSTSCRIPT,
            Helper::Tesseract => &TESSERACT,
            Helper::SevenZip => &SEVENZIP,
            Helper::Cuda => &CUDA,
            Helper::CudaSpeech => &CUDA_SPEECH,
            Helper::Links => &LINKS,
            Helper::Tunnel => &TUNNEL,
            Helper::Translate => &TRANSLATE,
            Helper::CudaTranslate => &CUDA_TRANSLATE,
        }
    }
    /// What it is for, in the words of the pages.
    pub fn title(self) -> &'static str {
        match self {
            Helper::Ffmpeg => "Video and sound",
            Helper::Rife => "Smooth motion",
            Helper::Upscale => "Upscale",
            Helper::Cutout => "Background remover",
            Helper::Repair => "AI repair",
            Helper::Whisper => "Speech to text",
            Helper::Rare => "Rare formats",
            Helper::Pandoc => "More documents",
            Helper::Office => "Old office files",
            Helper::Calibre => "E-books",
            Helper::Ghostscript => "PostScript",
            Helper::Tesseract => "Picture subtitles",
            Helper::SevenZip => "Rare archives",
            Helper::Cuda => "NVIDIA for pictures and films",
            Helper::CudaSpeech => "NVIDIA for speech",
            Helper::Links => "Films from links",
            Helper::Tunnel => "Links to this PC",
            Helper::Translate => "Translation",
            Helper::CudaTranslate => "NVIDIA for translation",
        }
    }
    /// Those that make sense on this PC.
    pub fn offered() -> Vec<Helper> {
        Helper::ALL.into_iter().filter(|h| (!h.cuda() || X64 && crate::win::nvidia()) && !crate::policy::refuses(*h)).collect()
    }
    /// Whether it was made with Microsoft's C++ libraries outside of it.
    fn wants_runtime(self) -> bool {
        matches!(self, Helper::Repair | Helper::Whisper | Helper::Cuda | Helper::CudaSpeech | Helper::Translate | Helper::CudaTranslate)
    }
    /// Ticked at first, because many tools want it.
    pub fn usual(self) -> bool {
        matches!(self, Helper::Ffmpeg)
    }
    /// Only for NVIDIA cards.
    pub fn cuda(self) -> bool {
        matches!(self, Helper::Cuda | Helper::CudaSpeech | Helper::CudaTranslate)
    }
    /// A short name for command lines and settings.
    pub fn id(self) -> &'static str {
        self.info().folder.rsplit('/').next().unwrap_or_default()
    }
    /// Another module this one comes through.
    pub fn through(self) -> Option<Helper> {
        matches!(self.info().parts, [Part::Engine(_)]).then_some(Helper::Rare)
    }
    pub fn by_id(id: &str) -> Option<Helper> {
        Helper::ALL.into_iter().find(|h| h.id() == id)
    }
    /// Where the choice of model is kept.
    pub fn key(self) -> String {
        format!("{}.model", if self == Helper::Whisper { "speech" } else { self.id() })
    }
    /// The model in use.
    pub fn model(self) -> Option<&'static Model> {
        let m = self.info().models;
        let id = prefs::get(&self.key());
        m.iter().find(|m| m.id == id).or(m.first())
    }
    /// What still has to be fetched, in megabytes.
    pub fn left(self) -> u32 {
        let program = if ready(self) { 0 } else { self.info().mb + self.through().map_or(0, Helper::left) };
        program + self.model().filter(|m| !has_model(self, m)).map_or(0, |m| m.mb)
    }
}

/// What it takes to fetch all of these, where shared parts count once.
pub fn together(list: &[Helper]) -> u32 {
    let mut all: Vec<Helper> = list.iter().copied().chain(list.iter().filter_map(|h| h.through())).filter(|h| !is_ready(*h)).collect();
    all.sort_by_key(|h| h.id());
    all.dedup();
    all.iter().map(|h| h.left() - h.through().map_or(0, Helper::left)).sum()
}

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Say where fetched programs live. Call this before anything else.
pub fn set_dir(d: PathBuf) {
    if std::env::var_os("GYRE_HELPERS").is_some() {
        dir();
        return;
    }
    tools::also_look_in(d.join(FFMPEG.folder));
    let _ = DIR.set(d);
}

pub fn dir() -> PathBuf {
    DIR.get_or_init(|| {
        let d = std::env::var_os("GYRE_HELPERS").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("Gyre").join("helpers"));
        tools::also_look_in(d.join(FFMPEG.folder));
        d
    })
    .clone()
}

/// The folder of a helper, whether it is there or not.
pub fn folder(h: Helper) -> PathBuf {
    dir().join(h.info().folder)
}

fn ready(h: Helper) -> bool {
    h.info().main.is_empty() && h.through().is_none() || program(h).is_some()
}

/// A program the user has installed, in one of the usual folders.
fn installed(at: &str) -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(std::env::var_os).map(|r| PathBuf::from(r).join(at)).find(|p| p.exists())
}

/// The program of a helper, when it is there.
fn program(h: Helper) -> Option<PathBuf> {
    let own = folder(h).join(h.info().main);
    match h {
        Helper::Ffmpeg => tools::find(Tool::Ffmpeg).filter(|_| tools::find(Tool::Ffprobe).is_some()),
        Helper::Repair => (own.is_file() && folder(h).join("onnxruntime.dll").is_file()).then_some(own),
        Helper::Office => installed("LibreOffice/program/soffice.exe").or_else(|| own.is_dir().then_some(own)),
        Helper::Calibre => installed("Calibre2/ebook-convert.exe").or_else(|| own.is_dir().then_some(own)),
        Helper::Ghostscript => installed("gs").or_else(|| own.is_dir().then_some(own)),
        Helper::Tesseract => installed("Tesseract-OCR/tesseract.exe").or_else(|| own.is_dir().then_some(own)),
        Helper::Pandoc if !own.is_file() => std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join("pandoc.exe")).find(|p| p.is_file()),
        _ => own.is_file().then_some(own),
    }
}

pub fn has_model(h: Helper, m: &Model) -> bool {
    folder(h).join(m.file).is_file()
}

/// The file of a model, inside the folder of its helper.
pub fn file_of(m: &Model) -> &'static str {
    m.file
}

/// Whether a helper can start right away.
pub fn is_ready(h: Helper) -> bool {
    ready(h) && h.model().is_none_or(|m| has_model(h, m))
}

/// The program, or the model when there is only that.
pub fn need(h: Helper) -> Result<PathBuf> {
    if crate::policy::refuses(h) { bail!(crate::policy::WORDS) }
    if !is_ready(h) {
        return Err(anyhow!(Missing(h)));
    }
    match h.model() {
        Some(m) if h.info().main.is_empty() => Ok(folder(h).join(m.file)),
        _ => program(h).ok_or_else(|| anyhow!(Missing(h))),
    }
}

/// The file of the model in use.
pub fn model_file(h: Helper) -> Result<PathBuf> {
    let m = h.model().ok_or_else(|| anyhow!("{} has no models", h.info().name))?;
    if has_model(h, m) { Ok(folder(h).join(m.file)) } else { Err(anyhow!(Missing(h))) }
}

/// Whether Gyre fetched something for it, and so may take it away again.
pub fn fetched(h: Helper) -> bool {
    folder(h).is_dir()
}

pub fn remove(h: Helper) -> Result<()> {
    let f = folder(h);
    if f.exists() {
        std::fs::remove_dir_all(f)?;
    }
    tools::look_again();
    Ok(())
}

pub fn remove_model(h: Helper, m: &Model) -> Result<()> {
    for f in files(m.parts) {
        let p = folder(h).join(f);
        if p.is_file() {
            std::fs::remove_file(p)?;
        }
    }
    Ok(())
}

fn files(parts: &'static [Part]) -> Vec<&'static str> {
    parts.iter().flat_map(|p| match p {
        Part::File(_, _, n) => vec![*n],
        Part::Some(_, l) => l.iter().map(|f| f.1).collect(),
        Part::Whole(..) | Part::Engine(_) => vec![],
    }).collect()
}

/// Fetch what is missing: the program, and the model in use.
pub fn fetch(h: Helper, cx: Cx) -> Result<()> {
    if crate::policy::refuses(h) || crate::policy::off("modules") { bail!(crate::policy::WORDS) }
    let i = h.info();
    let program = !ready(h);
    let model = h.model().filter(|m| !has_model(h, m));
    if let Some(t) = h.through().filter(|t| program && !ready(*t)) {
        let own = i.mb as f32 / h.left().max(1) as f32;
        fetch(t, Cx { say: &|f| (cx.say)(f * (1.0 - own)), cancel: cx.cancel })?;
        return fetch(h, Cx { say: &|f| (cx.say)(1.0 - own + f * own), cancel: cx.cancel });
    }
    if let Some(from) = shelf(h) { return bring(h, &from, cx); }
    if let [Part::Engine(id)] = i.parts {
        return if program { crate::rare::engine(id, cx) } else { Ok(()) };
    }
    let all = (if program { i.mb } else { 0 } + model.map_or(0, |m| m.mb)).max(1) as f32;
    let first = if program { i.mb as f32 / all } else { 0.0 };
    if program {
        // it is only there once every file is right
        let work = dir().join(format!("{}.new", i.folder));
        std::fs::create_dir_all(&work)?;
        parts(i.parts, &work, Cx { say: &|f| (cx.say)(f * first), cancel: cx.cancel })?;
        if h.wants_runtime() && !has_runtime() { parts(std::slice::from_ref(&RUNTIME), &work, Cx { say: &|_| {}, cancel: cx.cancel })?; }
        merge(&work, &folder(h))?;
        tools::look_again();
    }
    if let Some(m) = model {
        fetch_model(h, m, Cx { say: &|f| (cx.say)(first + f * (1.0 - first)), cancel: cx.cancel })?;
    }
    if is_ready(h) { Ok(()) } else { bail!("{} did not arrive whole", i.name) }
}

/// The folder of this module on the shelf the person or the company chose, for PCs without the internet.
fn shelf(h: Helper) -> Option<PathBuf> {
    let d = prefs::get("mod.folder");
    Some(PathBuf::from(d.trim()).join(h.id())).filter(|p| !d.trim().is_empty() && p.join(LIST).is_file())
}
/// Every file with its size and its sum, so nothing half copied is ever started.
const LIST: &str = "files.json";

fn below(d: &std::path::Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for e in std::fs::read_dir(d)? {
        let e = e?;
        if e.file_type()?.is_dir() { below(&e.path(), out)?; } else { out.push(e.path()); }
    }
    Ok(())
}

/// Put what this PC has of a module on a shelf, from which PCs without the internet can take it.
pub fn save(h: Helper, to: &std::path::Path, cx: Cx) -> Result<()> {
    let from = folder(h);
    let (mut files, to) = (vec![], to.join(h.id()));
    if from.is_dir() { below(&from, &mut files)?; }
    if files.is_empty() { bail!("{} was not installed by Gyre, so there is nothing to copy", h.info().name) }
    if to.exists() {
        if !to.join(LIST).is_file() { bail!("{} is there already, and it is something else", to.display()) }
        std::fs::remove_dir_all(&to)?;
    }
    let mut list = serde_json::Map::new();
    for (i, f) in files.iter().enumerate() {
        cx.go_on()?;
        let name = f.strip_prefix(&from)?;
        let dst = to.join("files").join(name);
        std::fs::create_dir_all(dst.parent().context("no folder")?)?;
        std::fs::copy(f, &dst)?;
        list.insert(name.to_string_lossy().replace('\\', "/"), net::hash_file(f)?.into());
        (cx.say)((i + 1) as f32 / files.len() as f32);
    }
    // the PC that takes it from here may have less in its Windows than this one
    if h.wants_runtime() {
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:/Windows".into())).join("System32");
        for f in self::files(std::slice::from_ref(&RUNTIME)).into_iter().filter(|f| !from.join(f).is_file()) {
            let (src, dst) = (system.join(f), to.join("files").join(f));
            if !src.is_file() { continue; }
            std::fs::copy(&src, &dst)?;
            list.insert(f.into(), net::hash_file(&dst)?.into());
        }
    }
    // the list comes last, so a shelf without one is not whole
    std::fs::write(to.join(LIST), serde_json::to_string_pretty(&serde_json::json!({ "module": h.id(), "gyre": env!("CARGO_PKG_VERSION"), "files": list }))?)?;
    Ok(())
}

fn bring(h: Helper, from: &std::path::Path, cx: Cx) -> Result<()> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(from.join(LIST))?)?;
    let files = v["files"].as_object().context("The list of this module cannot be read")?;
    let work = dir().join(format!("{}.new", h.info().folder));
    if work.exists() { std::fs::remove_dir_all(&work)?; }
    for (i, (name, sum)) in files.iter().enumerate() {
        cx.go_on()?;
        if wanted(name, &[("**", "")]).is_none() { bail!("The list of this module names a file outside its folder") }
        let dst = work.join(name);
        std::fs::create_dir_all(dst.parent().context("no folder")?)?;
        std::fs::copy(from.join("files").join(name), &dst).with_context(|| format!("{name} could not be copied"))?;
        if !net::hash_file(&dst)?.eq_ignore_ascii_case(sum.as_str().unwrap_or_default()) {
            let _ = std::fs::remove_dir_all(&work);
            bail!("{name} is not as it should be. Nothing was installed");
        }
        (cx.say)((i + 1) as f32 / files.len() as f32);
    }
    // files of an earlier version go, those the person has beside them stay
    merge(&work, &folder(h))?;
    tools::look_again();
    if is_ready(h) { Ok(()) } else { bail!("What {} needs is not all in that folder. Save it there again", h.info().name) }
}

pub fn fetch_model(h: Helper, m: &Model, cx: Cx) -> Result<()> {
    if crate::policy::refuses(h) || crate::policy::off("modules") { bail!(crate::policy::WORDS) }
    parts(m.parts, &folder(h), cx)
}

/// Move everything over, next to what is there already.
fn merge(from: &std::path::Path, to: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let dst = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            merge(&e.path(), &dst)?;
        } else {
            std::fs::rename(e.path(), dst)?;
        }
    }
    std::fs::remove_dir(from)?;
    Ok(())
}

fn parts(list: &[Part], to: &std::path::Path, cx: Cx) -> Result<()> {
    let n = list.len() as f32;
    for (k, p) in list.iter().enumerate() {
        let say = |f: f32| (cx.say)((k as f32 + f) / n);
        let cx = Cx { say: &say, cancel: cx.cancel };
        match p {
            Part::File(url, sha, name) => {
                let to = to.join(name);
                if !to.is_file() {
                    net::download(url, &to, sha, cx)?;
                }
            }
            Part::Whole(url, sha, pick) => {
                let pack = to.join(if url.ends_with(".zip") { "pack.zip" } else { "pack.7z" });
                net::download(url, &pack, sha, cx)?;
                unpack(&pack, to, pick)?;
                std::fs::remove_file(&pack)?;
            }
            Part::Some(url, list) => some(url, list, to, cx)?,
            Part::Engine(id) => crate::rare::engine(id, cx)?,
        }
    }
    Ok(())
}

/// Where an entry of an archive goes, if it is wanted.
fn wanted(name: &str, pick: &[(&str, &str)]) -> Option<String> {
    let name = name.replace('\\', "/");
    // everything, as it lies in the archive
    if let [("**", _)] = pick {
        return (!name.split('/').any(|p| p == "..") && !name.starts_with('/') && !name.contains(':')).then_some(name);
    }
    pick.iter().find_map(|(from, to)| match from.strip_prefix('*') {
        Some(end) => name.ends_with(end).then(|| name.rsplit('/').next().unwrap_or(&name).to_string()),
        None => (name == *from || name.ends_with(&format!("/{from}"))).then(|| to.to_string()),
    })
}

fn unpack(pack: &std::path::Path, dst: &std::path::Path, pick: &[(&str, &str)]) -> Result<()> {
    let put = |name: String, r: &mut dyn Read| -> Result<()> {
        let to = dst.join(name);
        std::fs::create_dir_all(to.parent().context("no folder")?)?;
        std::io::copy(r, &mut std::fs::File::create(to)?)?;
        Ok(())
    };
    if pack.extension().is_some_and(|e| e == "7z") {
        // an installer is an archive with a program in front of it, and that program knows the first letters too
        let b = std::fs::read(pack)?;
        let whole = |i: &usize| b.get(*i..*i + 32).is_some_and(|h| {
            let mut c = flate2::Crc::new();
            c.update(&h[12..32]);
            h.starts_with(b"7z\xbc\xaf\x27\x1c") && c.sum().to_le_bytes() == h[8..12]
        });
        let at = (0..b.len()).find(whole).context("This is not a 7z file")?;
        let mut r = sevenz_rust2::ArchiveReader::new(std::io::Cursor::new(&b[at..]), sevenz_rust2::Password::empty())?;
        r.for_each_entries(|e, r| {
            match wanted(e.name(), pick).filter(|_| !e.is_directory()) {
                Some(n) => put(n, r).map_err(|e| std::io::Error::other(e.to_string()))?,
                None => { std::io::copy(r, &mut std::io::sink())?; }
            }
            Ok(true)
        })?;
        return Ok(());
    }
    let mut z = zip::ZipArchive::new(std::fs::File::open(pack)?)?;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let name = f.name()?.to_string();
        if let Some(n) = wanted(&name, pick) {
            put(n, &mut f)?;
        }
    }
    Ok(())
}

/// A piece of a file on the web, read as it is needed.
struct Stream<'a> {
    url: &'a str,
    start: u64,
    at: u64,
    end: u64,
    buf: Vec<u8>,
    read: usize,
    cx: Cx<'a>,
    say: &'a dyn Fn(u64),
}

impl Read for Stream<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.read == self.buf.len() {
            if self.at >= self.end {
                return Ok(0);
            }
            let upto = (self.at + (4 << 20)).min(self.end) - 1;
            let mut tries = 0;
            self.buf = loop {
                self.cx.go_on().map_err(std::io::Error::other)?;
                match net::part(self.url, self.at, upto) {
                    Ok(b) if !b.0.is_empty() => break b.0,
                    // a long download may well be interrupted for a moment
                    r if tries >= 4 => return Err(std::io::Error::other(r.err().map_or("The connection was lost".to_string(), |e| e.to_string()))),
                    _ => { tries += 1; std::thread::sleep(std::time::Duration::from_secs(tries)); }
                }
            };
            self.at += self.buf.len() as u64;
            self.read = 0;
            (self.say)(self.at - self.start);
        }
        let n = out.len().min(self.buf.len() - self.read);
        out[..n].copy_from_slice(&self.buf[self.read..self.read + n]);
        self.read += n;
        Ok(n)
    }
}

/// Fetch a few files out of a large zip without fetching the rest.
fn some(url: &str, list: &[(&str, &str, &str)], dst: &std::path::Path, cx: Cx) -> Result<()> {
    let u16 = |b: &[u8], i: usize| b.get(i..i + 2).map_or(0, |v| u16::from_le_bytes([v[0], v[1]]) as u64);
    let u32 = |b: &[u8], i: usize| b.get(i..i + 4).map_or(0, |v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as u64);
    let (_, size) = net::part(url, 0, 0)?;
    let (tail, _) = net::part(url, size.saturating_sub(65_557), size - 1)?;
    let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06").context("This is not a zip file")?;
    let (n, at) = (u32(&tail, end + 12), u32(&tail, end + 16));
    if n == 0 || n > 8 << 20 {
        bail!("This zip file is not as expected");
    }
    let (index, _) = net::part(url, at, at + n - 1)?;
    let mut found = Vec::new();
    let mut i = 0;
    while index.get(i..i + 4) == Some(b"PK\x01\x02") {
        let (nl, xl, cl) = (u16(&index, i + 28) as usize, u16(&index, i + 30) as usize, u16(&index, i + 32) as usize);
        let name = String::from_utf8_lossy(index.get(i + 46..i + 46 + nl).unwrap_or_default()).into_owned();
        if let Some(l) = list.iter().find(|l| l.0 == name) {
            found.push((l, u16(&index, i + 10), u32(&index, i + 20), u32(&index, i + 24), u32(&index, i + 42)));
        }
        i += 46 + nl + xl + cl;
    }
    if found.len() != list.len() {
        bail!("This zip file is not as expected");
    }
    let all: u64 = found.iter().map(|f| f.2).sum();
    let mut done = 0u64;
    for ((_, to, sha), how, packed, plain, at) in found {
        let to = dst.join(to);
        if to.is_file() && net::hash_file(&to)? == *sha {
            done += packed;
            continue;
        }
        let (head, _) = net::part(url, at, at + 29)?;
        let start = at + 30 + u16(&head, 26) + u16(&head, 28);
        std::fs::create_dir_all(to.parent().context("no folder")?)?;
        let half = to.with_extension("part");
        let before = done;
        let say = |n: u64| (cx.say)((before + n) as f32 / all as f32);
        // some of these are larger than the memory anyone would give for them
        let from = Stream { url, at: start, end: start + packed, start, buf: vec![], read: 0, cx: Cx { say: &|_| {}, cancel: cx.cancel }, say: &say };
        let mut from: Box<dyn Read> = match how {
            0 => Box::new(from),
            8 => Box::new(flate2::read::DeflateDecoder::new(from).take(plain + 1)),
            _ => bail!("This zip file is not as expected"),
        };
        let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&half)?);
        let copied = std::io::copy(&mut from, &mut out).and_then(|_| std::io::Write::flush(&mut out));
        drop(out);
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&half);
            cx.go_on()?;
            return Err(e.into());
        }
        done += packed;
        if net::hash_file(&half)? != *sha {
            std::fs::remove_file(&half)?;
            bail!("The download did not arrive as it should. Nothing was kept.");
        }
        std::fs::rename(half, to)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_files_are_picked() {
        let p = &[("*.dll", ""), ("bin/ffmpeg.exe", "ffmpeg.exe")];
        assert_eq!(wanted("Release/ggml.dll", p).as_deref(), Some("ggml.dll"));
        assert_eq!(wanted("ffmpeg-8/bin/ffmpeg.exe", p).as_deref(), Some("ffmpeg.exe"));
        assert_eq!(wanted("ffmpeg-8/doc/ffmpeg.exe.html", p), None);
    }

    /// `cargo test -p gyre-tools the_runtime -- --ignored`: Microsoft's libraries arrive as they should be.
    #[test]
    #[ignore]
    fn the_runtime_arrives() {
        let t = crate::Temp::new().unwrap();
        parts(std::slice::from_ref(&RUNTIME), &t.0, crate::tests::cx()).unwrap();
        for f in files(std::slice::from_ref(&RUNTIME)) { assert_eq!(crate::win::version(&t.0.join(f)), Some((14, 51)), "{f}"); }
    }

    #[test]
    fn what_is_missing_can_be_told_apart() {
        let e = anyhow!(Missing(Helper::Rife)).context("smooth");
        assert_eq!(e.downcast_ref::<Missing>(), Some(&Missing(Helper::Rife)));
        for h in Helper::ALL {
            let m = h.info().models;
            assert!(m.iter().all(|m| files(m.parts).contains(&m.file) && m.mb > 0), "{}", h.info().name);
            assert_eq!(Helper::by_id(h.id()), Some(h));
            assert!(h.info().parts.iter().chain(m.iter().flat_map(|m| m.parts)).all(|p| match p { Part::File(_, s, _) | Part::Whole(_, s, _) => s.len() == 64, Part::Some(_, l) => l.iter().all(|f| f.2.len() == 64), Part::Engine(_) => true }));
        }
    }

    /// `GYRE_HELPERS=somewhere cargo test -p gyre-tools fetch_all -- --ignored` fetches every helper for real.
    #[test]
    #[ignore]
    fn fetch_all() {
        let only = std::env::var("ONLY").unwrap_or_default();
        for h in Helper::ALL {
            if only.is_empty() || only == h.info().name {
                fetch(h, crate::tests::cx()).unwrap_or_else(|e| panic!("{}: {e:#}", h.info().name));
                for m in h.info().models.iter().filter(|m| std::env::var("ALL").is_ok() && !has_model(h, m)) {
                    fetch_model(h, m, crate::tests::cx()).unwrap_or_else(|e| panic!("{}: {e:#}", m.name));
                }
            }
        }
    }
}
