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

/// The skins that ship with Gyre. The first one is the default.
pub fn built_in() -> Vec<Skin> {
    macro_rules! skin {
        ($id:literal) => {
            Skin::parse(
                $id,
                include_str!(concat!("../../../skins/", $id, "/skin.toml")),
                include_str!(concat!("../../../skins/", $id, "/wheel.glsl")),
            )
            .expect(concat!("built-in skin ", $id))
        };
    }
    vec![skin!("spiral-glass"), skin!("pearl-shell"), skin!("eclipse"), skin!("halftone"), skin!("liquid-metal")]
}
