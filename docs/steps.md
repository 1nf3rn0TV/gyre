# Every step

The wheel offers ready-made choices. A step can take your own numbers and words too, on a slice you [make yourself](recipes.md), on the command line and for [AI agents](agents.md).

Write them in a row with a bar between them: `resize 1920 max | strip | to webp 82`. `gyre list photo.jpg` shows the steps behind the slices, and `gyre steps photo.jpg` the ones on this page.

## Pictures, GIFs and films

| Step | What it does |
|---|---|
| `adjust light=10 contrast=15 colour=20 warmth=5 shadows=20 highlights=-20 fade=10 vignette=40` | Brightness, exposure, contrast, saturation, temperature and dark edges, each from -100 to 100, fade and vignette from 0. Name only what should change |
| `resize 800x600 fill` | Exactly this size, with the edges cut off. pad adds a background instead, such as pad back=blur, black, white, clear or #102030, and stretch pulls it |
| `resize x720` | This height. 1280x is a width, 1280 the longer side, 50% and 2x a share. max at the end never makes it larger |
| `crop 10%,5%,80%,90%` | The part to keep: left, top, width and height, in percent or pixels |
| `crop 5:4` | Any shape, around what matters |
| `straighten 2.5` | So many degrees, without empty corners |
| `frame back=#334155-#0f172a pad=10 radius=3 shadow=50 shape=16:9` | A background with room around the picture. back is a colour, two for a fade, auto, dark, glow, blur, white or clear. kind=window adds a title bar |
| `meme "top words" "bottom words" size=1.1` | White words with a black edge. Either can be empty, as "" |
| `caption "words above"` | A white band with words on top |
| `stamp text "words" at=bottom-right` | Words in a corner. Without at they go all over it. stamp picture "C:\logo.png" at=top-left puts a logo there |
| `hide 10,20,30,5 50,50,10,10 pixels` | Cover these places, blur, censor: left, top, width and height in percent. solid makes them black, and without a word they are blurred |
| `overlay "C:\drawing.png"` | A PNG with clear parts laid over it, best in the same size. For words, arrows or drawings you made yourself |

## Pictures

| Step | What it does |
|---|---|
| `to svg auto edge=2048` | Detect a logo, drawing, photograph or illustration. Set the longest side from 256 to 4096 pixels |
| `frame screenshot` | Window frame with rounded corners, padding, a shadow and a gradient |
| `sticker 12 #ffffff` | 512 pixel transparent sticker. Outline width 0 to 48 and hex colour. Use background remove first for a photo |
| `to svg logo colors=6 detail=75` | Editable curves. logo and illustration detect a palette automatically or take colors=2 to 32. photo keeps shading, bw outlines shapes and lineart follows dark strokes on light paper. detail ranges from 0 to 100 |
| `to svg lineart` | Trace the middle of thin lines as strokes. For small drawings try upscale 2x model=drawing before tracing |
| `rotate 12` | Any angle |
| `round 12` | Round corners, in percent of the shorter side |
| `sharpen 80` | Up to 100. denoise 60 takes noise away |
| `background #f2323a` | Any colour behind what is in front |
| `to jpg 80 1920px` | Quality and longest side at once, for every format |
| `to webp 82 \| called "{name} web"` | The name of the result. called comes last, and works after any step |
| `info title="Holiday" author="Ada" copyright="Ada" comment="By the sea" taken="2026-07-14 18:30"` | What the photo says about itself. Empty takes it out |
| `together grid gap=10 round=8 back=#101014 shape=1:1` | A collage of all of them. Also tiles, side, stack and sheet |
| `film mp4 2` | A slide show, so many seconds for each picture |

## Films, GIFs and sound

| Step | What it does |
|---|---|
| `trim 1:02 1:30` | Keep what is between these times. trim start 5, trim -10 end, trim first 10 and trim last 10 work too |
| `cut 3-4.5 10-12` | Take these times out |
| `speed 1.35` | From 0.05 to 20 |
| `split 45` | Pieces of 45 seconds. Also split half, split 3 parts and split 25mb |

## Films and sound

| Step | What it does |
|---|---|
| `trim first 10 \| called "{name} short"` | The name of the result. called comes last, and works after any step |
| `bleep 3-4.5` | A tone over these times |
| `sound volume -3` | So many decibels. Also louder 6, bass 8, treble 5, and pitch 2 for half tones up |
| `compress 9.5mb` | The largest size it may have |

## Films

| Step | What it does |
|---|---|
| `fade 1.5` | Seconds in and out, picture and sound |
| `pictures 12.5` | The picture at this second. pictures every 10 takes one every ten seconds |
| `smooth 60` | So many pictures a second |
| `slow 3` | Slow motion with new pictures in between, up to 16 |
| `sound replace "C:\song.mp3"` | Another sound. mix keeps the old one too |
| `subs burn "C:\words.srt"` | Write subtitles into the picture. add puts them in as a track, take 1 gets the first track out. Without a file Gyre listens and writes them |
| `subs write en` | Listen and write an SRT, in this language |
| `lut "C:\look.cube"` | The colours of a LUT file |
| `info title="Holiday" artist="Ada" date=2026 comment="By the sea"` | What the film says about itself |

## Sound

| Step | What it does |
|---|---|
| `fade in 2` | Seconds. fade out 2, or fade 2 for both |
| `slowed 0.8` | Slower and deeper with some echo. nightcore 1.25 goes the other way |
| `loop 3` | So many times |
| `info title="Song" artist="Ada" album="Tide" track=3 genre="Ambient" cover="C:\cover.jpg"` | What the song says about itself. cover=none takes the picture out |

## PDFs

| Step | What it does |
|---|---|
| `pages first \| called "{name} cover"` | The name of the result. called comes last, and works after any step |
| `pages keep 1-3,7-last` | Only these pages, in this order. pages remove 2,4 takes some away. odd, even, first, last and -1 work too |
| `pages order 3,1,2` | Put pages in this order |
| `pages split 1-3 4-last` | A file for each part. pages split 5 makes files of five pages, pages split 3 parts three files |
| `rotate right 2-4` | Only these pages. left and half work too |
| `crop 5` | Take this much off every edge, in percent. crop 5,5,90,90 is left, top, width and height |
| `stamp text "Draft" colour=#cc2222 clear=20 pages=1-3` | Words across the page. at=top-right and size=24 put them in a corner |
| `stamp numbers 1/9 at=bottom-right from=3 pages=2-last` | Page numbers. page writes Page 1 |
| `stamp picture "C:\logo.png" at=top-right size=18 clear=90` | A logo on the pages |
| `sign "C:\signature.png" last 60,82,30,8` | A signature on this page: left, top, width and height in percent |
| `redact 1:10,20,30,5 2:0,0,100,8` | Black out places for good, as page:left,top,width,height in percent. redact personal finds mail addresses and numbers |
| `password set "the password"` | Lock it. password remove takes it off, with the password sent along |
| `info title="Report" author="Ada" subject="Sales" keywords="2026"` | What the PDF says about itself |

## Tables

| Step | What it does |
|---|---|
| `sort 2 down` | By this column. Without down the smallest comes first |

## Subtitles

| Step | What it does |
|---|---|
| `shift -1.5` | Seconds. shift 2 1.04 also stretches the time |

## Documents, Slides, Tables, Code, Subtitles, Pictures, Sound, Films and PDFs

| Step | What it does |
|---|---|
| `translate fr` | Into this language, on this PC |

## Any file

| Step | What it does |
|---|---|
| `parts 25mb` | Pieces of this size. glue puts them together again |
