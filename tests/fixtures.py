# Makes sample photos so the tests never touch real ones.
import sys, os, random, shutil, math
from PIL import Image, ImageDraw, ImageFilter
root = sys.argv[1]; shutil.rmtree(root, ignore_errors=True)
trip = os.path.join(root, 'Trip'); os.makedirs(os.path.join(trip, 'Day 2')); os.makedirs(os.path.join(root, 'Elsewhere'))
def scene(seed, w, h):
    r = random.Random(seed); u = lambda a, b: tuple(int(r.uniform(a, b)) for _ in range(3))
    top, low = Image.new('RGB', (w, h), u(70, 170)), Image.new('RGB', (w, h), u(170, 250))
    img = Image.composite(low, top, Image.linear_gradient('L').resize((w, h))); d = ImageDraw.Draw(img)
    for k in range(4):
        f, p = r.uniform(3, 8), r.uniform(0, 6)
        line = [(x, h*(.45+.13*k) + h*.05*(math.sin(x/w*f+p) + .5*math.sin(x/w*f*2.3+p))) for x in range(0, w+20, 20)]
        d.polygon(line + [(w, h), (0, h)], fill=tuple(int(c*(1-.17*k)) for c in u(40, 130)))
    return img
for i in range(1, 9):
    w, h = [(3000, 2000), (2000, 3000), (2400, 2400)][i % 3]
    if i == 2: w, h = 2000, 3000
    im = scene(i, w, h); ex = Image.Exif(); ex[0x010F] = 'TestCam'; ex[0x9003] = '2024:05:01 10:00:00'
    if i == 2: im = im.rotate(90, expand=True); ex[0x0112] = 6   # sideways file, upright photo
    im.save(os.path.join(trip, f'IMG_{i}.jpg'), quality=90, exif=ex)
scene(20, 900, 600).save(os.path.join(trip, 'IMG_10.png'))
scene(21, 900, 600).save(os.path.join(trip, 'Day 2', 'inner.jpg'))
open(os.path.join(trip, 'IMG_9.jpg'), 'wb').write(b'not a photo')
open(os.path.join(trip, 'notes.txt'), 'w').write('keep me')
spot = Image.new('RGB', (1200, 800), (150, 170, 190)); ImageDraw.Draw(spot).ellipse((580, 380, 620, 420), fill=(20, 10, 10)); spot.save(os.path.join(root, 'spot.png'))
