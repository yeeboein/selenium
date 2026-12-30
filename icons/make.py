# A camera built from triangles on a rounded blue square. Writes icon.ico, icon.png, icon.icns and ui/logo.svg from the same shapes.
# python icons/make.py <preview.png>
from PIL import Image, ImageDraw
import math, sys
C = (32, 36.5); hexa = [(C[0]+11.5*math.cos(math.radians(60*i)), C[1]+11.5*math.sin(math.radians(60*i))) for i in range(6)]
V0, V1, V2, V3, V4, V5 = hexa; A, B, G, D, T, U = (9, 21), (55, 21), (55, 52), (9, 52), (32, 21), (32, 52)
P, Q = (25, 12), (39, 12); L, R = (20, 21), (44, 21)
tris = [((L, P, T), '#ffffff'), ((P, Q, T), '#dbe8ff'), ((Q, R, T), '#a9c8ff'),
  ((A, T, V4), '#ffffff'), ((T, V4, V5), '#e4eeff'), ((T, B, V5), '#cfe0ff'), ((B, V5, V0), '#b3cfff'), ((B, G, V0), '#94baff'), ((G, V0, V1), '#7faaff'),
  ((G, U, V1), '#94baff'), ((U, V1, V2), '#b3cfff'), ((U, D, V2), '#cfe0ff'), ((D, V2, V3), '#dbe8ff'), ((D, A, V3), '#eef4ff'), ((A, V3, V4), '#f7faff')]
lens = ['#0d2a66', '#081a42', '#050f28', '#0a1f4e', '#17479f', '#2f7bff']
tris += [((C, hexa[i], hexa[(i+1) % 6]), lens[i]) for i in range(6)]
BLUE = '#1764f0'
def draw(s):
    n = s*8; k = n/64; im = Image.new('RGBA', (n, n)); d = ImageDraw.Draw(im); d.rounded_rectangle([0, 0, n-1, n-1], n*.23, fill=BLUE)
    for t, c in tris: d.polygon([(x*k, y*k) for x, y in t], fill=c, outline=c)
    return im.resize((s, s), Image.LANCZOS)
ims = [draw(s) for s in (256, 128, 64, 48, 32, 24, 16)]
ims[0].save('icons/icon.ico', append_images=ims[1:], sizes=[i.size for i in ims])
ims[0].save('icons/icon.png')
mac = Image.new('RGBA', (1024, 1024)); mac.alpha_composite(draw(824), (100, 100)); mac.save('icons/icon.icns') # Mac icons leave a margin
svg = ''.join(f'<path fill="{c}" stroke="{c}" stroke-width=".3" d="M' + 'L'.join(f'{x:.2f} {y:.2f}' for x, y in t) + 'Z"/>' for t, c in tris)
open('ui/logo.svg', 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14.7" fill="{BLUE}"/>{svg}</svg>')
sheet = Image.new('RGBA', (640, 270), '#07090d'); x = 6
for i in ims: sheet.paste(i, (x, 6), i); x += i.width+8
sheet.save(sys.argv[1])
