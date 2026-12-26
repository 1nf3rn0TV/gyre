//! The text people paste into an AI to get a skin back.

use crate::{Skin, SkinError};

const GUIDE: &str = include_str!("../../../docs/skins.md");

/// Everything an AI needs to write a skin. With `base`, the skin on screen is included to start from.
/// The idea goes at the very end, so it can be typed straight after pasting.
pub fn skin_prompt(base: Option<&Skin>) -> String {
    let mut s = String::from(
        "You are making a skin for Gyre, a Windows app that shows a wheel of choices under the cursor while a file is dragged.\n\
         Read the guide, then make the skin I describe at the end.\n\n\
         Answer with one single code block and nothing else. The block holds the whole skin: the settings, the line\n\
         === wheel.glsl === and then the shader. I copy that block and paste it into Gyre, so it must be complete.\n\n\
         Before you answer, check these: count is not always 8, the picked slice is very clear, the centre stays readable,\n\
         ground() comes before anything that calls backdrop(), every loop is for (int i = 0; i < N; i++), all text is plain ASCII.\n\n",
    );
    s.push_str(GUIDE);
    if let Some(b) = base {
        s.push_str(&format!(
            "\n## A finished skin to start from\n\nThis is \"{}\". Keep what my idea does not change, and give the new skin its own name.\n\n```\n{}```\n",
            b.name,
            b.to_text()
        ));
    }
    s.push_str("\n## My idea\n\n");
    s
}

/// What to send back to the AI when its skin did not work.
pub fn fix_prompt(error: &SkinError, text: &str) -> String {
    let near = match error {
        SkinError::Shader { line, .. } => text
            .split_once(crate::SPLIT)
            .and_then(|(_, g)| g.trim_start_matches(['\r', '\n']).lines().nth(*line as usize - 1))
            .map(|l| format!("That line is:\n{}\n\n", l.trim()))
            .unwrap_or_default(),
        _ => String::new(),
    };
    format!(
        "Gyre could not use this skin:\n\n{error}\n\n{near}Fix it, check the rest for the same mistake, and answer with the whole skin again as one single code block."
    )
}
