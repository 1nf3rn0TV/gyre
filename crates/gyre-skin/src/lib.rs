//! Skins: what they are made of, how they are checked, and how they become something a graphics card can run.
//!
//! A skin is `skin.toml` (name, wheel shape, settings) and `wheel.glsl` (the look). Nothing in here touches
//! Windows or the graphics card, so all of it can be tested anywhere.

mod check;
mod prompt;
mod shader;
mod skin;

pub use check::check_source;
pub use prompt::{fix_prompt, skin_prompt};
#[cfg(feature = "web")]
pub use shader::{to_web, to_web_ring};
pub use shader::{to_hlsl, Hlsl};
pub use skin::{hex, parse_hex, slug, Kind, Page, Shape, Skin, Value, Var};

/// Most slices a wheel can have. Matches the array in `prelude.glsl`.
pub const MAX_SLICES: usize = 12;
/// Most settings a shader can read. Matches the array in `prelude.glsl`.
pub const MAX_VARS: usize = 16;
/// The line between the two halves of a skin written as one block of text.
pub const SPLIT: &str = "=== wheel.glsl ===";

/// Why a skin was refused, in words the person making it can act on.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SkinError {
    #[error("{0}")]
    Settings(String),
    #[error("wheel.glsl line {line}: {message}")]
    Shader { line: u32, message: String },
    #[error("{0}")]
    Format(String),
}

pub type Result<T> = std::result::Result<T, SkinError>;

macro_rules! shipped {
    ($($id:literal),* $(,)?) => {
        &[$(($id, include_str!(concat!("../../../skins/", $id, "/skin.toml")), include_str!(concat!("../../../skins/", $id, "/wheel.glsl")))),*]
    };
}

/// The skins that ship with Gyre, in the order they are shown: name of the folder, settings, shader.
/// The first one is the default.
const SHIPPED: &[(&str, &str, &str)] = shipped![
    "spiral-glass", "pearl-shell", "eclipse", "halftone", "liquid-metal",
    "chronos-tourbillon", "nixie-phosphor-scope", "mariner-brass-sextant", "vinyl-strobe-turntable",
    "enigma-rotor-telegraph", "pelagic-ctenophore", "morpho-wing-mandala", "mycelium-fairy-ring",
    "chambered-nautilus", "succulent-dew-rosette", "chartres-rose", "glacial-dendrite",
    "quicksilver-ferro", "marangoni-bubble", "kintsugi-celadon", "kozu-origami-shuriken",
    "ukiyo-e-makie-wave", "linen-embroidery-hoop", "risograph-bauhaus-dial", "illuminated-wax-crest",
    "outrun-cyber-shield", "dot-matrix-handheld", "eurorack-patch-bay", "y2k-atomic-pod",
    "phosphor-radar-hud", "piedra-del-sol", "beton-brut-oculus", "alhambra-zellij",
    "ulfberht-buckler", "pentelic-colonnade", "forno-napoletano", "hinoki-wagashi-bento",
    "monte-carlo-roulette", "studded-brick-ring", "denim-enamel-pins", "event-horizon",
    "borealis-ice-crown", "hermetic-transmutation", "plasma-globe", "quantum-cloud-chamber",
    "oculus-mirabilis", "moire-kinetic", "abyssal-bathymetry-atlas", "braided-knot",
    "groovy-lava-blossom", "monza-carbon", "cotton-candy-cloud", "iron-thorn-rose",
    "coral-tidepool-cove", "prism-foil-star",
    "radiolarian-silica", "darkfield-diatom", "peacock-ocellus", "baltic-amber",
    "beeswax-honeycomb", "spruce-rosette-guitar", "concert-french-horn", "reel-to-reel-deck",
    "cathedral-pipe-organ", "walnut-kalimba-tines", "aperture-iris", "kodachrome-reel",
    "darkroom-safelight", "brass-kaleidoscope", "fresnel-lighthouse", "blood-orange-yuzu",
    "espresso-rosetta-cup", "macaron-wreath", "welsh-slate-charcuterie", "midnight-izakaya-ramen",
    "winged-scarab-lapis", "imperial-jade-bi", "obsidian-chimalli-shield", "charred-birch-lantern",
    "clockwork-ouroboros", "cockpit-artificial-horizon", "submarine-bulkhead-porthole", "locomotive-driving-flywheel",
    "carbide-hazard-sawblade", "bakelite-rotary-dial", "pop-art-halftone", "mucha-art-nouveau",
    "constructivist-poster", "impasto-palette", "sumi-e-enso", "amethyst-geode",
    "obsidian-caldera", "bismuth-hopper", "labradorite-opal", "pyrite-ammonite",
    "parquet-citadel", "astral-d20-core", "pinball-pop-bumper", "sisal-bullseye",
    "jade-mahjong-wreath", "dyson-heliosphere", "xenomorph-carapace", "voyager-golden-record",
    "hardlight-aegis", "apollo-dsky-telemetry", "suede-dreamcatcher", "vintage-postage-stamp",
    "winter-snowglobe", "edo-furin-chime", "cosmic-disco-mirrorball",
    "braun-atelier-hi-fi-dial", "sbb-mondaine-railway-clock", "field-machined-encoder", "polaroid-spectrum-bezel",
    "leica-brass-rangefinder", "karesansui-zen-garden", "shoji-cedar-washi", "venetian-terrazzo-stone",
    "nordic-bentwood-birch", "ando-concrete-light-slit", "vignelli-metro-diagram", "pantone-swatch-fan",
    "prussian-cyanotype", "nightingale-coxcomb", "letterpress-braille", "pendulum-harmonograph",
    "tensegrity-strut-ring", "phyllotaxis-golden-spiral", "chladni-cymatic-plate", "travertine-sundial",
    "borosilicate-lab-torus", "diamond-ring-eclipse", "dichroic-museum-prism", "anamorphic-bokeh-lens",
    "obsidian-raindrop-pond", "herbarium-specimen-folio", "dendro-timber-cross-section", "kumiko-asanoha-cypress",
    "nordic-bisque-stoneware", "paper-cut-shadowbox-tiers", "vault-chrome-tumbler", "titanium-cassette-aero",
    "prussian-lacquer-nib", "clous-de-paris-dial", "ceran-induction-hob", "bridle-saddle-medallion",
    "savile-row-herringbone", "aizome-shibori-linen", "alpine-ripstop-puffer", "manila-rope-sailcloth",
    "carta-e-ink-folio", "glyph-polycarbonate", "sculpted-pbt-carousel", "spatial-liquid-glass",
    "axidraw-plotter-card", "skyspace-twilight-oculus", "nordic-alpine-mist", "lunar-phase-medallion",
    "salar-salt-flat-mirror", "magnetic-dipole-field",
];

/// The skins that ship with Gyre. The first one is the default.
pub fn built_in() -> Vec<Skin> {
    SHIPPED.iter().map(|(id, settings, glsl)| Skin::parse(id, settings, glsl).unwrap_or_else(|e| panic!("built-in skin {id}: {e}"))).collect()
}

/// One of them, without reading the others.
pub fn shipped(id: &str) -> Option<Skin> {
    SHIPPED.iter().find(|s| s.0 == id).and_then(|(id, settings, glsl)| Skin::parse(id, settings, glsl).ok())
}
