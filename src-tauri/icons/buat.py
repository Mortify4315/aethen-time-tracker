"""Gambar bahan ikon tray (jalankan ulang hanya kalau desainnya berubah): python3 icons/buat.py dari src-tauri/"""
import io
from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont

N, K = 44, 8  # 2x ukuran tray 22 px, digambar 8x lalu dikecilkan
SAGE, GELAP = "#8fbf8e", "#142414"
f = TTFont("../ui/geist.woff2"); f.flavor = None
buf = io.BytesIO(); f.save(buf)

def huruf(px):
    buf.seek(0); t = ImageFont.truetype(io.BytesIO(buf.getvalue()), px * K); t.set_variation_by_axes([650]); return t

# Ikon utama satu warna: ubin putih dengan isi gelap. Di Mac isinya dilubangi (lihat icon.rs) dan warnanya diatur macOS.
UBIN, REDUP, ISI = "#ffffff", "#b4bac2", "#182230"
def kotak(nama, warna, gambar=None):
    im = Image.new("RGBA", (N * K, N * K)); d = ImageDraw.Draw(im)
    d.rounded_rectangle((K, 3 * K, 43 * K - 1, 41 * K - 1), 10 * K, fill=warna)
    if gambar: gambar(d)
    im.resize((N, N), Image.LANCZOS).save(f"icons/{nama}.png")

def jam(d):
    d.ellipse((10.5 * K, 10.5 * K, 33.5 * K, 33.5 * K), outline=ISI, width=int(3.2 * K))
    t = [(22, 16.5), (22, 22.5), (26, 24.5)]
    d.line([(x * K, y * K) for x, y in t], fill=ISI, width=int(3.2 * K), joint="curve")
    for x, y in t: d.ellipse(((x - 1.6) * K, (y - 1.6) * K, (x + 1.6) * K, (y + 1.6) * K), fill=ISI)

def jeda(d):
    for x in (14.5, 24.5): d.rounded_rectangle((x * K, 13 * K, (x + 5) * K, 31 * K), 2 * K, fill=ISI)

kotak("mati", REDUP, jam); kotak("jeda", UBIN, jeda); kotak("jalan", UBIN)
kotak("tanya", "#b3402a", lambda d: d.text((22 * K, 22 * K + 30 * K * .355), "?", font=huruf(30), fill="#fff", anchor="ms"))

# Tema jambu biji: lingkaran hijau, daging pink, daun
KULIT, PINK, PUCAT, JAMBU = "#4d7a4c", "#ff9fae", "#ffd9da", "#4a0f1f"
def buah(nama, daging=None, gambar=None, kulit=KULIT):
    im = Image.new("RGBA", (N * K, N * K)); d = ImageDraw.Draw(im); T = 24.5
    def bulat(r, w): d.ellipse(((22 - r) * K, (T - r) * K, (22 + r) * K, (T + r) * K), fill=w)
    d.chord((21 * K, -5 * K, 33 * K, 7 * K), 20, 200, fill="#8fbf8e")
    bulat(19.5, kulit)
    if daging: bulat(16.5, daging)
    if gambar: gambar(d)
    im.resize((N, N), Image.LANCZOS).save(f"icons/{nama}.png")
def muka(d):
    for x in (15, 29): d.ellipse(((x - 2.2) * K, 20 * K, (x + 2.2) * K, 24.4 * K), fill=GELAP)
    d.arc((16 * K, 21 * K, 28 * K, 32 * K), 25, 155, fill=GELAP, width=int(2.4 * K))
def jeda2(d):
    for x in (15.5, 24.5): d.rounded_rectangle((x * K, 16.5 * K, (x + 4) * K, 32.5 * K), K, fill=JAMBU)
buah("jambu-mati", None, muka, SAGE); buah("jambu-jalan", PINK); buah("jambu-jeda", PUCAT, jeda2)

def atlas(nama, px, sel):  # 0-9, ':' dan 'j', satu sel per huruf
    t = huruf(px); im = Image.new("RGBA", (12 * sel * K, N * K)); d = ImageDraw.Draw(im)
    for i, c in enumerate("0123456789:j"): d.text(((i + .5) * sel * K, 22 * K + px * K * .355), c, font=t, fill=ISI, anchor="ms")
    im.resize((12 * sel, N), Image.LANCZOS).save(f"icons/{nama}.png")
atlas("besar", 27, 18); atlas("kecil", 19, 12)
