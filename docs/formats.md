# Formats and tools

What the wheel offers depends on the file. The tables below give examples. See [Every slice](slices.md) for documents, archives, fonts, subtitles and more. Some tools need [modules](modules.md).

## Convert

Press Shift. The wheel shows up to eight formats that fit the file.

| You drag | It can become |
|---|---|
| A picture | JPG, PNG, WebP, AVIF, PDF, GIF, ICO, TIFF, BMP |
| A video | MP4, WebM, GIF, MP3, MOV, MKV, WAV, AVI, M4A |
| Sound | MP3, WAV, FLAC, M4A, OGG, Opus, AAC, AIFF |

A video can become a sound file: Gyre keeps the sound track.

## Files Gyre can read

**Pictures:** PNG, JPG, WebP, GIF, BMP, TIFF, ICO, QOI, TGA, EXR, HDR, DDS, PNM, PPM, PGM and PBM. AVIF, HEIC and JPEG XL need FFmpeg.

**Video, with FFmpeg:** MP4, MKV, WebM, MOV, AVI, M4V, MPG, WMV, FLV, TS, OGV and 3GP.

**Sound, with FFmpeg:** MP3, WAV, FLAC, M4A, AAC, OGG, Opus, WMA, AIFF and AC3.

## Tools

Press Ctrl.

| Tool | Works on | What you get |
|---|---|---|
| Compress | JPG, PNG, WebP, video, sound | A smaller file. Video becomes MP4, sound becomes MP3 |
| Under 10 MB | Video | A video small enough for most chats and mail |
| Half size | Pictures, GIF, video | Half the width and height |
| Rotate | Pictures, video | A quarter turn to the right |
| Mirror | Pictures | Left and right swapped |
| Square | Pictures | Cut to a square from the middle |
| Strip info | JPG, PNG, video, sound | No location, camera or other hidden details |
| One PDF | Several pictures | One PDF with a page for each |
| Read text | Pictures | The text in the picture, on your clipboard |
| Mute | Video | No sound |
| 2x faster | GIF, video, sound | Double speed |
| Take frame | GIF, video | One picture from it, as PNG |
| Even volume | Sound | The same loudness from start to end |
| Cut silence | Sound | No silence at the start and end |
| Mono | Sound | One channel in place of two |

If Compress cannot make a file smaller, it says so and leaves no copy behind.

**Read text** uses the text recognition that is part of Windows. It knows the languages installed in your Windows settings.

## Actions

Press Alt. These work for every file and folder.

| Action | What it does |
|---|---|
| Copy path | Puts the full path on the clipboard |
| Copy | Puts the file on the clipboard, ready to paste in a folder or a chat |
| Copy to | Asks for a folder and copies the file there |
| Move to | Asks for a folder and moves the file there |
| Zip | Makes one zip beside the files |
| Terminal | Opens a terminal in that folder |

*Copy to* and *Move to* are done by Windows itself, so Ctrl+Z in Explorer undoes them.
