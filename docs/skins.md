# Making a Gyre skin

Gyre shows a wheel under the cursor during a drag or when you use a [keyboard shortcut](keyboard.md). The wheel has 2 to 12 slices. A skin decides how the
wheel looks. It has two parts: settings people can change, and a GLSL function that draws the wheel.

## The format

A skin is one block of text: the settings (TOML), then the line `=== wheel.glsl ===`, then the shader.

```
gyre = 1

[skin]
name = "Soft ring"
author = "Your name"
about = "One plain ring. The picked slice lights up."
license = "CC0-1.0"

[wheel]
label_radius = 0.72
twist = 0.0
open_turn = 0.6

[page]
ink = "#f4f4f6"
paper = "#101114"
font = "Bahnschrift, Segoe UI Variable Display"

[vars]
accent = { kind = "color", label = "Accent", value = "#2fd6a3" }
text = { kind = "color", label = "Text", value = "#e9ebee" }
text_picked = { kind = "color", label = "Picked text", value = "#06110d" }
text_center = { kind = "color", label = "Centre text", value = "#f4f4f6" }
gap = { kind = "number", label = "Gap", value = 0.02, min = 0.0, max = 0.08 }

=== wheel.glsl ===
vec3 ground(vec2 p) {
  return vec3(0.06, 0.065, 0.075) + accent * 0.10 * exp(-length(p) * 1.4);
}

float ring(vec2 p) {
  Slice s = slice_at(p, (1.0 - open) * 0.6);
  float outer = mix(0.5, 1.0, open) + 0.05 * s.heat;
  float across = abs(s.r - 0.5 * (outer + 0.45)) - 0.5 * (outer - 0.45);
  float along = (abs(s.angle) - 0.5 * s.width) * s.r + gap;
  return max(across, along);
}

vec4 wheel(vec2 p) {
  vec4 o = vec4(0.0);
  if (length(p) > 1.5) { return o; }
  Slice s = slice_at(p, (1.0 - open) * 0.6);
  float d = ring(p);
  lay(o, vec3(0.0), 0.45 * exp(-max(d, 0.0) * 9.0) * clamp(open, 0.0, 1.0));
  if (desktop) { lay(o, backdrop(p, 0.08) * 0.35, cover(s.r - 0.40)); }
  vec3 c = backdrop(p, 0.06) * 0.4 + 0.07;
  c = mix(c, accent * (0.8 + 0.2 * noise(p * 6.0 + time)), s.heat);
  c += 0.25 * exp(-length(p - mouse) * 3.0) * mouse_on;
  lay(o, c, cover(d));
  lay(o, accent, progress_arc(p, 0.40, 0.012));
  return o;
}
```

## Settings

`[skin]`: `name` (required, 40 characters), `author`, `about` (one short sentence), `license`.

`[wheel]`: what Gyre needs to know to place text and read the pointer. It must match what the shader draws.
- `label_radius`: how far from the centre the slice text sits. 0.45 to 1.1, the wheel's edge is 1.0.
- `plate`: only for skins that draw a plate of a fixed size under every name. How much of the slice's width at `label_radius` the plate has, such as 0.6. Names are made small enough for it and stay on it. Leave it out otherwise: Gyre then puts each name in the middle of its slice.
- `twist`: how much slices curve. 0 for straight slices. If you use it, the shader must turn slices by the same amount:
  `slice_at(p, (1.0 - open) * open_turn + twist * (length(p) - 0.7))`.
- `open_turn`: how far slices are turned back, in radians, while the wheel opens.

`[page]`: colours and font of the settings page while this skin is shown. `ink` is the text, `paper` the background.
They must be easy to read on each other and match `ground()`.

`[vars]`: every line becomes a control in Gyre and a variable with the same name in the shader.

| kind | Control | In the shader | Extra keys |
|---|---|---|---|
| `color` | colour picker | `vec3` | |
| `number` | slider | `float` | `min`, `max`, `step` |
| `toggle` | switch | `bool` | |
| `choice` | buttons | `int`, first option is 0 | `options = ["a", "b"]` |
| `font` | font list | not available | |

Every skin has these, and you can set your own values for them: `accent`, `text`, `text_picked`, `text_center`
(colours), `font`, `font_size`, `font_weight`, `size` (wheel radius), `speed` (how fast `time` runs). Fonts are a list:
Gyre uses the first one that is installed. Names use lowercase letters, digits and `_`. 16 settings at most, fonts not counted.
Add three to six settings of your own that really change the look.

## Shader

Write two functions. `ground` must come before anything that calls `backdrop`.

- `vec3 ground(vec2 p)`: the background of the settings page. Never drawn over the desktop.
- `vec4 wheel(vec2 p)`: the wheel, over anything. Start with `vec4 o = vec4(0.0);`, put layers on it, return it.

`p` is the position: `0,0` is the wheel's centre, its edge is about 1.0, y goes up. Slice 0 is at the top and the rest
follow clockwise. Keep 0.0 to 0.40 free for the text in the centre. Nothing is drawn past about 1.7, so let light fade out before that.

What `wheel` returns covers the desktop only where its alpha is above 0. `lay(o, colour, amount)` puts a layer on top.
To add light without covering anything, use `o.rgb += light;`.

| Name | What it is |
|---|---|
| `float time` | seconds, already multiplied by the speed setting |
| `float open` | 0 closed to 1 open. It springs, so it goes a little past 1. Make the wheel grow with it |
| `float count` | number of slices, 2 to 12. Never assume 8 |
| `vec2 mouse`, `float mouse_on` | where the cursor is, in the same space as `p`, and 0 to 1 for whether it is there |
| `float progress` | 0 to 1 while a file is being worked on |
| `float radius` | wheel radius in pixels. One pixel is `1.0 / radius` |
| `bool desktop` | true when the real desktop is behind the wheel. Text in the centre then needs something behind it |
| `Slice slice_at(vec2 p, float turn)` | which slice `p` is in: `.id`, `.angle` from the slice's middle, `.width` in radians, `.heat`, `.r` distance from the centre |
| `float heat(float id)` | 0 to 1: how much slice `id` is picked. It springs too. Make the picked slice very clear |
| `float label_half(float id)` | half the width of the slice's text, to keep detail off it |
| `vec3 backdrop(vec2 p, float blur)` | what is behind the wheel, blurred. Move `p` to bend it like glass. 0.07 is a good blur |
| `void lay(inout vec4 o, vec3 colour, float amount)` | put a layer on top |
| `float cover(float d)` | turns a distance (negative inside) into a smooth edge |
| `float progress_arc(vec2 p, float r, float w)` | the progress ring at radius `r`, half as thick as `w`. Always draw it |
| `hash(vec2)`, `noise(vec2)`, `fbm(vec2)` | random and smooth noise, 0 to 1 |
| `TAU` | a full turn |

## Rules

- GLSL 4.50, plain functions. No `uniform`, `layout`, textures, `#include` or `#version`. `#define` is fine.
- Loops must look like `for (int i = 0; i < 32; i++)`, with a plain number of 128 or less. All loops multiplied together: 100,000 at most.
- Write decimals in full: `1.0`, not `1`. Give every variable a value before using it. `smoothstep` needs the smaller edge first.
- Settings are not known at compile time: use them inside functions, not in `const` lines.
- It runs for every pixel of every frame. Call `fbm` and `backdrop` a few times, not dozens.
- Text on the wheel must be easy to read over a very dark and a very bright desktop.
- Plain ASCII only.
