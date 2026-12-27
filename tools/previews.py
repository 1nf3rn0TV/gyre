"""Makes the moving previews in the README and on the website.

The wheel and the studio are drawn by the app itself (`gyre --film`). This script only decides what happens and adds the
mouse pointer, the dragged file and the pressed key on top. Needs a built Gyre, ffmpeg, numpy and Pillow.

    python tools/previews.py [wheel] [skins] [studio]
"""
import json, math, os, subprocess, sys, tempfile, threading
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GYRE = next(p for p in (f"{ROOT}/target/release/gyre.exe", f"{ROOT}/target/debug/gyre.exe") if os.path.exists(p))
GYRE = os.environ.get("GYRE_EXE", GYRE)
TMP = tempfile.mkdtemp(prefix="gyre-previews-")
ENV = dict(os.environ, GYRE_HOME=TMP + "/home")
W, H, FPS = 1280, 720, 60
HD = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]


def noise(x, seed, octaves=6):
    """Smooth one-dimensional noise, for the ridges."""
    rng, out, amp, freq = np.random.default_rng(seed), np.zeros_like(x), 1.0, 1.0
    for _ in range(octaves):
        g = rng.uniform(-1, 1, 4096)
        p = x * freq + 100
        i = np.floor(p).astype(int); f = p - i; f = f * f * (3 - 2 * f)
        out += amp * (g[i % 4096] * (1 - f) + g[(i + 1) % 4096] * f)
        amp *= 0.5; freq *= 2.03
    return out


def wallpaper(w, h):
    """A red sun over ridges. Made here, so the previews show nobody's desktop."""
    s = 2; W2, H2 = w * s, h * s
    y, x = np.mgrid[0:H2, 0:W2].astype(np.float32); u, v = x / H2, y / H2
    def grad(t, stops):
        t = np.clip(t, 0, 1)[..., None]; out = np.zeros(t.shape[:2] + (3,), np.float32)
        for (a, ca), (b, cb) in zip(stops, stops[1:]):
            k = np.clip((t - a) / (b - a), 0, 1); m = (t >= a)
            out = np.where(m, np.array(ca) * (1 - k) + np.array(cb) * k, out)
        return out
    img = grad(v / 0.86, [(0, (9, 8, 11)), (0.45, (25, 16, 21)), (0.78, (66, 34, 36)), (1.0, (128, 66, 54))])
    cx, cy, r = 0.5 * w / h, 0.44, 0.235
    d = np.hypot(u - cx, v - cy)
    img += np.exp(-np.maximum(d - r, 0) * 5.5)[..., None] * np.array([74, 27, 20])
    sun = grad((v - cy + r) / (2 * r), [(0, (255, 232, 210)), (0.55, (255, 172, 134)), (1.0, (236, 96, 78))])
    k = np.clip((r - d) * H2 * 0.5 + 0.5, 0, 1)[..., None]
    img = img * (1 - k) + sun * k
    rng = np.random.default_rng(4)
    for _ in range(170):
        sx, sy = rng.uniform(0, w / h), rng.uniform(0, 0.42) ** 1.2
        if math.hypot(sx - cx, sy - cy) > r + 0.03:
            q = np.exp(-((u - sx) ** 2 + (v - sy) ** 2) * (H2 * 0.75) ** 2 * rng.uniform(0.4, 1.4))
            img += q[..., None] * rng.uniform(60, 200)
    xs = np.arange(W2) / H2
    for i, (base, tall, color, f) in enumerate([(0.60, 0.085, (66, 37, 40), 2.0), (0.68, 0.10, (42, 25, 30), 2.6), (0.79, 0.11, (24, 16, 20), 3.1), (0.91, 0.09, (11, 9, 12), 4.2)]):
        top = base - tall * (np.abs(noise(xs * f, 11 + i)) * 0.9 - 0.25)
        m = np.clip((v - top[None, :]) * H2 + 0.5, 0, 1)[..., None]
        haze = np.exp(-np.clip(v - top[None, :], 0, 1) * 9)[..., None] * np.array([34, 14, 11]) * (1 - i * 0.24)
        img = img * (1 - m) + (np.array(color) + haze) * m
    img += rng.normal(0, 1.1, img.shape[:2])[..., None]
    out = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).resize((w, h), Image.LANCZOS)
    return out


def arrow(px=30):
    """The mouse pointer."""
    s = 8; im = Image.new("RGBA", (px * s, px * s)); d = ImageDraw.Draw(im)
    k = px * s / 24
    pts = [(3, 2), (3, 18.2), (7.2, 14.4), (10, 20.8), (12.9, 19.5), (10.2, 13.3), (15.8, 13.1)]
    pts = [(a * k, b * k) for a, b in pts]
    d.polygon(pts, fill=(255, 255, 255, 255)); d.line(pts + pts[:2], fill=(12, 12, 14, 255), width=int(1.15 * k), joint="curve")
    return im.resize((px, px), Image.LANCZOS)


def round_card(im, r):
    s = 4; m = Image.new("L", (im.width * s, im.height * s)); ImageDraw.Draw(m).rounded_rectangle((0, 0, m.width - 1, m.height - 1), r * s, fill=255)
    im = im.convert("RGBA"); im.putalpha(m.resize(im.size, Image.LANCZOS)); return im


def file_card(paper):
    """The picture being dragged, the way Windows shows it under the pointer."""
    pic = round_card(paper.crop((340, 60, 940, 510)).resize((116, 87), Image.LANCZOS), 9)
    out = Image.new("RGBA", (156, 127)); sh = Image.new("RGBA", out.size); sh.paste((0, 0, 0, 170), (20, 24), pic.split()[3])
    out.alpha_composite(sh.filter(ImageFilter.GaussianBlur(8))); out.alpha_composite(pic, (20, 18)); return out


def key(label, down):
    f = ImageFont.truetype("C:/Windows/Fonts/SegUIVar.ttf", 21 * 3)
    try: f.set_variation_by_axes([600, 20])
    except Exception: pass
    w = 3 * 104; h = 3 * 50; dy = 3 * (5 if down else 0)
    im = Image.new("RGBA", (w + 24, h + 48)); d = ImageDraw.Draw(im)
    d.rounded_rectangle((12, 24, 12 + w, 24 + h), 36, fill=(120, 6, 14, 255) if down else (14, 10, 13, 235))
    face = (12, 12 + dy, 12 + w, h - 6 + dy)
    d.rounded_rectangle(face, 36, fill=(236, 28, 44, 255) if down else (44, 36, 41, 250), outline=(255, 160, 166, 160) if down else (255, 255, 255, 46), width=3)
    d.text(((face[0] + face[2]) / 2, (face[1] + face[3]) / 2 - 3), label, font=f, fill=(255, 255, 255, 255), anchor="mm")
    return im.resize((im.width // 3, im.height // 3), Image.LANCZOS)


def ease(t): t = min(max(t, 0), 1); return t * t * t * (t * (t * 6 - 15) + 10)


def path(points, t):
    """A smooth way through (time, x, y) points, resting at each."""
    for (t0, x0, y0), (t1, x1, y1) in zip(points, points[1:]):
        if t <= t1: k = ease((t - t0) / (t1 - t0)); return x0 + (x1 - x0) * k, y0 + (y1 - y0) * k
    return points[-1][1:]


def faded(im, a):
    if a >= 1: return im
    im = im.copy(); im.putalpha(im.split()[3].point(lambda v: int(v * max(a, 0)))); return im


def record(mode, size, script, frames, paint, name, real=None):
    """Runs Gyre, paints each frame, and keeps a nearly lossless master."""
    g = subprocess.Popen([GYRE, mode, f"{size[0]}x{size[1]}"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=ENV)
    errs = []; first = threading.Event()
    def listen():
        for l in g.stderr: errs.append(l.decode(errors="replace").strip()); first.set()
        first.set()
    threading.Thread(target=listen, daemon=True).start()
    def feed():
        try: g.stdin.write(("\n".join(script) + "\n").encode()); g.stdin.close()
        except OSError: pass
    threading.Thread(target=feed, daemon=True).start()
    if real:
        first.wait(60); size = tuple(int(v) for v in errs[0].split()[1].split("x"))
    n = size[0] * size[1] * 4; master = f"{TMP}/{name}.mkv"
    e = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", f"{size[0]}x{size[1]}", "-r", str(FPS), "-i", "-",
                          "-c:v", "libx264rgb", "-preset", "ultrafast", "-crf", "6", master], stdin=subprocess.PIPE)
    for i in range(frames):
        raw = g.stdout.read(n)
        if len(raw) < n: sys.exit(f"Gyre stopped at frame {i}: {errs[-3:]}")
        im = Image.frombytes("RGBA", size, raw); im.putalpha(255)
        paint(i / FPS, im); e.stdin.write(im.tobytes())
    e.stdin.close(); e.wait(); g.wait()
    return master


def export(master, *outs):
    jobs = [subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-i", master, *o]) for o in outs]
    if any(j.wait() for j in jobs): sys.exit("ffmpeg could not write a preview")


def webp(path, size, q=78, fps=FPS):
    """A moving picture with round, see-through corners, so it sits well on a dark page and on a light one."""
    (w, h), mask = size, f"{TMP}/{os.path.basename(path)}.png"
    big = Image.new("L", (w * 4, h * 4)); ImageDraw.Draw(big).rounded_rectangle((0, 0, w * 4 - 1, h * 4 - 1), 18 * 4, 255)
    big.resize((w, h), Image.LANCZOS).save(mask)
    return ["-i", mask, "-filter_complex", f"[0:v]fps={fps},scale={w}:{h}:flags=lanczos,format=rgba[v];[1:v]format=gray[m];[v][m]alphamerge",
            "-c:v", "libwebp_anim", "-loop", "0", "-q:v", str(q), "-compression_level", "4", path]


def mp4(path, w, crf=20):
    return ["-vf", f"scale={w}:-2:flags=lanczos,format=yuv420p", "-c:v", "libx264", "-preset", "slow", "-crf", str(crf), "-movflags", "+faststart", path]


def still(src, t, out, w):
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", str(t), "-i", src, "-frames:v", "1", "-vf", f"scale={w}:-2:flags=lanczos", out], check=True)


def wheel(paper):
    """Shift for the formats, Ctrl for the tools, and a slice that opens its outer ring."""
    cx, cy, R = 640, 356, 206; home = (250, 760); ctrl, drop, end = 3.05, 5.95, 7.9
    with open(f"{ROOT}/site/src/wheels.json", encoding="utf8") as f: one, two = json.load(f)["Sunset.jpg"][:2]  # the app's own words
    a, b = len(one), len(two); pick = next(i for i, s in enumerate(two) if s[0] == "Enhance"); ring = two[pick][3]
    def on(i, n, r=0.72): a = i / n * math.tau; return cx + math.sin(a) * r * R, cy - math.cos(a) * r * R
    # where a choice of the ring sits, as in crates/gyre-wheel (fan_label)
    def out(i):
        t = ((i - (len(ring) - 1) / 2) * math.tau / max(len(ring), 8) - 1.15 * 0.03) / 2 + pick / b * math.tau - 1.15 * 0.42; r = (0.73 / 0.381) ** 0.5 * R
        return cx + math.sin(t) * r, cy - math.cos(t) * r
    pts = [(0, *home), (0.95, cx, cy), (1.4, cx, cy), (1.75, *on(0, a)), (2.0, *on(1, a)), (2.3, *on(2, a)), (2.6, *on(3, a)), (3.0, *on(3, a)),
           *((3.3 + 0.27 * i, *on(4 + i, b)) for i in range(pick - 3)), (4.7, *on(pick, b)), (5.0, *out(3)), (5.25, *out(2)), (5.55, *out(1)), (6.5, *out(1)), (7.7, *home)]
    frames = int(end * FPS); s = ["skin spiral-glass", f"desktop {TMP}/paper.png", f"at {cx} {cy}", f"radius {R}"]
    for i in range(frames):
        t = i / FPS; x, y = path(pts, t); f = lambda at: abs(t - at) < 0.5 / FPS
        if f(1.2): s += ["open " + ",".join(c[0] for c in one), "centre Sunset.jpg|Convert"]
        if f(ctrl): s += ["turn " + ",".join(c[0] for c in two)] + [f"more {i} {'/'.join(r[0] for r in c[3])}" for i, c in enumerate(two) if c[3]]
        dx, dy = (x - cx) / R, (cy - y) / R; r = math.hypot(dx, dy); n = a if t < ctrl else b
        k = round((math.atan2(dx, dy) + 1.15 * (min(r, 1) - 0.7)) / math.tau * n) % n
        if 1.2 <= t < ctrl: s.append("centre Sunset.jpg|" + ("Convert" if r < 0.36 else one[k][1]))
        if ctrl <= t < drop:
            far = min(range(len(ring)), key=lambda j: math.dist((x, y), out(j)))
            s.append("centre Sunset.jpg|" + (ring[far] if r > 1.02 else two[k])[1])
        if f(drop): s.append("work")
        if t > drop: s.append(f"goal {min(1, (t - drop) / 0.55):.3f}")
        if f(drop + 0.62): s += ["done", "centre Done|Sunset large.jpg"]
        if f(drop + 1.3): s.append("close")
        s += [f"point {x:.2f} {y:.2f}", "frame"]
    arr, card = arrow(), file_card(paper); keys = [(key(n, False), key(n, True), a, b) for n, a, b in (("Shift", 1.13, 1.5), ("Ctrl", ctrl - 0.07, ctrl + 0.3))]
    def paint(t, im):
        x, y = path(pts, t); a = 1 - ease((t - drop) / 0.16)
        if a > 0: c = faded(card, 0.93 * a); im.alpha_composite(c, (int(x - 60), int(y - 40))) if 0 <= x - 60 and y - 40 < H else None
        if 0 <= x < W and 0 <= y < H: im.alpha_composite(arr, (int(x - 3), int(y - 2)))
        for up, down, a, b in keys:
            show = ease((t - a + 0.5) / 0.3) * (1 - ease((t - b - 0.25) / 0.35))
            if show > 0: kx = down if a <= t < b else up; im.alpha_composite(faded(kx, show), (int(cx - kx.width / 2), 632))
    export(record("--film", (W, H), s, frames, paint, "wheel"), webp(f"{ROOT}/docs/images/gyre.webp", (1000, 562)), mp4(f"{ROOT}/site/media/gyre.mp4", W))
    still(f"{ROOT}/site/media/gyre.mp4", 5.8, f"{ROOT}/site/media/gyre.webp", W)


def skins(paper):
    ids = ["spiral-glass", "pearl-shell", "eclipse", "halftone", "liquid-metal"]; cx, cy, R = 640, 352, 216; each = 2.1
    s = [f"desktop {TMP}/paper.png", f"at {cx} {cy}", f"radius {R}"]; frames = int(each * len(ids) * FPS)
    at = lambda t: (cx + math.sin(-0.5 + (t % each) * 2.5) * R * 0.74, cy - math.cos(-0.5 + (t % each) * 2.5) * R * 0.74)
    names = "MP4,WebM,GIF,MP3,MOV,MKV,WAV,AVI".split(",")
    for i in range(frames):
        t = i / FPS; k = int(t / each); u = t - k * each
        if i % int(each * FPS) == 0: s += [f"skin {ids[k]}", "open " + ",".join(names)]
        x, y = at(t); dx, dy = (x - cx) / R, (cy - y) / R
        twist = 1.15 if k == 0 else 0; j = round((math.atan2(dx, dy) + twist * (math.hypot(dx, dy) - 0.7)) / math.tau * 8) % 8
        s.append(f"centre Concert|to {names[j]}")
        if abs(u - (each - 0.3)) < 0.5 / FPS: s.append("close")
        s += [f"point {x:.2f} {y:.2f}", "frame"]
    arr = arrow()
    paint = lambda t, im: im.alpha_composite(arr, tuple(int(v) for v in np.subtract(at(t), (3, 2))))
    export(record("--film", (W, H), s, frames, paint, "skins"), webp(f"{ROOT}/docs/images/skins.webp", (900, 506), 72, 50))


def studio(paper):
    """Every skin once, then the accent colour: three taps, then a drag back."""
    size = (1240, 800); thumbs = [(724, 667), (828, 667), (932, 667), (1036, 667), (620, 667)]; swatch = (388, 222)
    pts = [(0, 830, 235), (0.5, 905, 300)]; clicks = []
    for i, (x, y) in enumerate(thumbs):
        t = 1.0 + i * 1.25; pts += [(t, x, y), (t + 0.12, x, y), (t + 0.62, 905, 300 + i * 12), (t + 0.8, 905, 300 + i * 12)]; clicks.append((t + 0.04, t + 0.12))
    pts += [(7.35, *swatch), (7.6, *swatch), (8.0, 60, 262), (8.5, 60, 262), (8.85, 190, 417), (9.45, 190, 417),
            (9.8, 386, 256), (10.35, 386, 256), (10.75, 190, 417), (10.95, 190, 417), (11.75, 42, 417), (11.9, 42, 417), (12.35, *swatch), (12.5, *swatch), (13.0, 830, 235)]
    clicks += [(7.42, 7.52), (8.04, 8.12), (8.89, 8.97), (9.84, 9.92), (10.79, 11.85), (12.39, 12.47)]
    frames = int(13 * FPS); s = []
    for i in range(frames):
        t = i / FPS; x, y = path(pts, t); s.append(f"move {x:.1f} {y:.1f}")
        s += ["down" for a, _ in clicks if abs(t - a) < 0.5 / FPS] + ["up" for _, b in clicks if abs(t - b) < 0.5 / FPS]
        s.append("frame")
    arr = arrow()
    def paint(t, im): x, y = path(pts, t); im.alpha_composite(arr, (int(x - 3), int(y - 2)))
    m = record("--film-studio", size, s, frames, paint, "studio", real=True)
    export(m, webp(f"{ROOT}/docs/images/studio.webp", (760, 472), 54, 25), mp4(f"{ROOT}/site/media/studio.mp4", 1224, 21))
    still(f"{ROOT}/site/media/studio.mp4", 0.8, f"{ROOT}/site/media/studio.webp", 1280)


def smooth(paper):
    """For the website's comparison: a clip with 12 pictures a second above what Gyre makes of it, in one file so both
    always show the same moment. Needs the tool for smooth motion: cargo build -p gyre-tools --examples"""
    size = (1080, 720); cx, cy, R = 540, 360, 236; frames = 4 * FPS
    s = ["skin spiral-glass", f"desktop {TMP}/paper.png", f"at {cx} {cy}", f"radius {R}"]; names = "GIF,MP4,WebM,WebP,APNG,MOV,AVIF,PNG".split(",")
    at = lambda t: (cx + math.sin(t * math.pi) * R * 1.02, cy - math.cos(t * math.pi) * R * 1.02)
    for i in range(-FPS, frames):
        t = i / FPS; x, y = at(t); dx, dy = (x - cx) / R, (cy - y) / R
        if i == -FPS: s.append("open " + ",".join(names))
        k = round((math.atan2(dx, dy) + 1.15 * 0.3) / math.tau * 8) % 8
        s += [f"centre Skate|to {names[k]}", f"point {x:.2f} {y:.2f}", "frame"]
    card, arr = file_card(paper), arrow()
    def paint(t, im): x, y = at(t - 1); im.alpha_composite(card, (int(x - 60), int(y - 40))); im.alpha_composite(arr, (int(x - 3), int(y - 2)))
    m = record("--film", size, s, frames + FPS, paint, "smooth"); few = f"{TMP}/few.mp4"
    # one turn more than is kept, so the pictures between the end and the start are made too
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", "1", "-i", m, "-vf", "fps=12:round=down,scale=out_color_matrix=bt709,format=yuv420p", *HD, "-c:v", "libx264", "-crf", "8", few], check=True)
    subprocess.run([f"{ROOT}/target/debug/examples/do.exe", "smooth 60", f"{TMP}/smooth", few], check=True, stderr=subprocess.DEVNULL)
    out = next(os.scandir(f"{TMP}/smooth")).path
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", few, "-i", out, "-filter_complex", "[0:v]fps=60:round=down,scale=900:600:flags=lanczos[a];[1:v]fps=60,scale=900:600:flags=lanczos[b];[a][b]vstack=shortest=1,trim=0:2,format=yuv420p", *HD,
                    "-c:v", "libx264", "-preset", "slow", "-crf", "23", "-movflags", "+faststart", f"{ROOT}/site/media/smooth.mp4"], check=True)


if __name__ == "__main__":
    what = sys.argv[1:] or ["wheel", "skins", "studio"]
    paper = wallpaper(W, H); paper.save(f"{TMP}/paper.png"); paper.save(f"{ROOT}/site/media/wallpaper.webp", quality=86)
    for w in what: globals()[w](paper)
    print("frames and settings of this run:", TMP)
