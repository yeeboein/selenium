# How much of the middle of each screenshot is lit up, from 0 to 1.
import json, sys
from PIL import Image
def lit(f):
    i = Image.open(f).convert('L'); w, h = i.size
    b = list(i.crop((w // 10, h // 8, w * 7 // 10, h * 8 // 10)).resize((200, 150)).getdata())
    return round(sum(v > 50 for v in b) / len(b), 3)
print(json.dumps([lit(f) for f in sys.argv[1:]]))
