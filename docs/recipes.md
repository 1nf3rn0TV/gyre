# Make a slice

A recipe is a line of steps. Try one on a photo, then put it on the wheel, use it in a terminal or let it run on a whole folder.

## Make a web photo

1. Open **Wheel > Your own**, select **Pictures** and press **Make a slice**.
2. Choose **Web photo** under **Ready-made**, or give the slice a name and paste the steps below.
3. Turn on **Only for pictures** and press **Save**.
4. Drag a photo, open the wheel and scroll to **Your own**. Drop the photo on the new slice.

```
resize 1920 max | strip | to webp 82
```

The first step limits the long side to 1920 pixels. The second removes photo information. The last makes a WebP at quality 82. The vertical bar passes the result of one step to the next.

## More recipes

| For | Steps |
|---|---|
| Detect a tracing style automatically | `to svg auto detail=65 edge=4096` |
| Trace a logo in six colours | `to svg logo colors=6 detail=75` |
| Trace ink as editable strokes | `to svg lineart` |
| Add a screenshot frame | `frame screenshot \| to png` |
| Outline an existing transparent cutout | `sticker 14 #ff6742 \| to png` |
| Make a sticker from a photo | `background remove \| sticker 12 \| to webp lossless` |
| Remove the main subject with AI | `background inpaint \| to png` |
| A round profile picture | `crop circle \| resize 512` |
| A small film for chat | `resize 720p \| compress 10mb` |
| A voice recording | `sound voice \| silence \| to mp3 128` |
| Several scans in one PDF | `scan \| pdf a4` |
| A GIF with smoother motion | `smooth 50 \| compress 10mb` |

Use a space between a word and its options. Write a time as `1:30` or `90s`, a size as `500kb` or `10mb`. A step has to fit what the previous step makes. A size target depends on the file. Some steps need [modules](modules.md).

## Compare an export

Open **SVG > Vectorize** or **Compress > JPEG preview** on a picture. Drag across the picture or select **Original**, **Split** or **Result**. The JPEG size is an estimate based on the preview. Fine textures, metadata and the resolution of the original affect the final size. JPEG fills transparent areas with white.

The SVG panel counts paths and bytes in a preview up to 800 pixels across. The 2K and 4K buttons set the maximum tracing resolution for the saved file. The result can differ from the preview, especially on thin lines. Use **Logo** for solid shapes or **Single strokes** for ink on light paper.

## Repair a picture

Open **Edit > Repair**. Paint a little beyond the object and include its shadow. Hold Shift to restore pixels. Quick repair fills from nearby colours and works best on simple backgrounds. For textures, choose **AI repair** after installing its optional module. The AI works on a 512 × 512 area scaled to include the selection and surrounding context. Large objects and repeating patterns may need another pass. Save a copy and check the edges.

## Find the words for a step

Turn on **In every console** in **Settings > General**, then open a fresh terminal. In the folder with a sample file, run these commands with its name.

```powershell
gyre list holiday.jpg
gyre formats jpg
gyre do "resize 1920 max | strip | to webp 82" holiday.jpg
```

`list` shows the steps behind the slices for that file. `formats` lists possible outputs. `do` runs the recipe. Keep the quotes around the whole recipe in a terminal so the shell passes the bars to Gyre. Leave those outer quotes off in the app.

On the wheel, an argument like `?text` asks for input. For an unattended job, supply the answer in the recipe. Steps that need a window or the clipboard aren't available in a [watched folder](watched-folders.md).

## Name the result

Put `called` after the step that makes the file. Put double quotes around a name with spaces. For example, this recipe in the app makes `holiday web.webp` from `holiday.jpg`.

```
to webp 82 | called "{name} web"
```

You can also set a pattern for all results in [Saving](settings.md#saving).

## Edit or share

Open a saved slice under **Your own** to change it. The cross removes it. To put a new recipe in the community list, choose **Share** in the editor. Review the public GitHub form before submitting it. Keep private names, passwords and local paths out of shared steps. Gyre rejects steps such as moving or shredding files in community recipes.
