"""Makes rare.txt: what the module for rare formats can read, and what each format can become.

Run it when the version of Filee in helper.rs changes:
    python make.py path/to/filee-cli.exe
It asks Filee for every format and keeps the targets that make sense, so a 3D model is not offered as a song.
"""
import concurrent.futures, json, pathlib, subprocess, sys

cli = sys.argv[1]


def ask(*a):
    return json.loads(subprocess.run([cli, 'formats', *a, '--json'], capture_output=True, check=True).stdout.decode('utf-8'))


ids = [f['id'] for f in ask()['formats']]
with concurrent.futures.ThreadPoolExecutor(8) as p:
    f = {d['id']: d for d in p.map(ask, ids)}

IMG = 'png jpg webp'.split()
# what each family may become, in the order people want it. A name in capitals is a whole family.
WANT = {
    'image': 'IMAGE VECTOR pdf docx hwpx cbz',
    'vector': 'png svg pdf jpg webp VECTOR IMAGE docx',
    'pdf': 'docx png jpg txt md html xlsx pptx epub svg DOCUMENT HWP PRESENTATION EBOOK IMAGE',
    'document': 'pdf docx md html txt odt rtf DOCUMENT HWP TEXT EBOOK EMAIL png jpg pptx zip',
    'hwp': 'pdf docx md html txt odt HWP DOCUMENT TEXT png jpg',
    'text': 'pdf docx html md txt odt TEXT DOCUMENT HWP EBOOK pptx png jpg',
    'spreadsheet': 'xlsx csv pdf json html ods md SPREADSHEET DATA docx txt',
    'presentation': 'pdf pptx png jpg docx md html txt PRESENTATION',
    'data': 'json csv xlsx yaml xml html md txt pdf png DATA',
    'ebook': 'epub pdf docx txt html md EBOOK',
    'video': 'mp4 webm gif mp3 mov VIDEO webp apng AUDIO SUBTITLE png jpg',
    'audio': 'mp3 wav flac m4a ogg AUDIO musicxml txt srt',
    'archive': 'zip 7z tar tgz ARCHIVE',
    'cad': 'pdf png svg dxf dwg jpg CAD MODEL3D eps',
    'font': 'ttf otf woff2 woff FONT png svg',
    'subtitle': 'srt vtt ass txt SUBTITLE',
    'model3d': 'stl obj glb 3mf png MODEL3D jpg pdf',
    'geo': 'geojson kml gpx csv shp kmz GEO json xlsx png svg',
}
lines = []
for i, d in f.items():
    have = list(d['targets'])
    far = {t: ','.join(e) for t, e in d.get('needsEngines', {}).items()}
    out = []
    for w in WANT[d['category']].split():
        for t in [k for k, v in f.items() if v['category'] == w.lower()] if w.isupper() else [w]:
            if t != i and t not in [o.split(':')[0] for o in out]:
                if t in have:
                    out.append(t)
                elif t in far:
                    out.append(f'{t}:{far[t]}')
    lines.append(f"{d['category']}|{i}|{' '.join(d['extensions'])}|{'w' if d['writable'] else ''}|{' '.join(out)}")
pathlib.Path(__file__).with_name('rare.txt').write_text('\n'.join(lines) + '\n', encoding='utf-8', newline='\n')
print(len(lines), 'formats')
