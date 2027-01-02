"""Odin'in puan tablosu ve puan çubuğunun başı. Kaynak: tasarim/odin/.
1 piksel = 1 sanat pikseli. Kök klasörde çalıştır: python tasarim/araclar/odin.py"""
import sys, numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as N
sys.path.insert(0, 'tasarim/araclar'); from sahneler import hx, sprite, BAYER, rect
OUT = 'assets/ui/'
GOLD, HI, LO, DARK = hx('ffd23a'), hx('fff0a0'), hx('a8700f'), hx('1c1203')

def down(a, k):
    h, w = int(a.shape[0]/k), int(a.shape[1]/k); o = np.zeros((h, w, 3))
    for j in range(h):
        for i in range(w):
            y, x = (j+.5)*k, (i+.5)*k; o[j,i] = np.median(a[max(int(y-1.5),0):int(y+2), max(int(x-1.5),0):int(x+2)].reshape(-1,3), 0)
    return o
# Başın dış çizgisi, 5.45 ekran pikselinde bir örneklenmiş görselin üstünde
EDGE = [(2,3),(5,2.5),(9,7),(16,12),(20,13),(24,10),(33,8.5),(39,10),(44,13),(50,9),(56,3),(59,2.5),(59.5,12),(56,20),(54,26),(51,28),(52,34),(54,40),(60,44),
    (58,49),(55,50),(56,56),(53,60),(51,58),(48,67),(45,67),(44,63),(39,71),(37.5,69),(36,63.5),(32,58),(28,60),(25.5,57),(18.5,59.5),(16,53.5),(12.5,52),
    (11,49),(8,47),(9,42),(4.5,39.5),(9,36),(9.5,33),(11.5,28),(9.5,21),(5,13),(2,7)]
def head():
    a = np.array(Image.open('tasarim/odin/puan-cubugu.png').convert('RGB')).astype(int)[110:510, 100:440]
    c = down(a, 5.45); m = Image.new('1', (c.shape[1], c.shape[0])); ImageDraw.Draw(m).polygon(EDGE, fill=1, outline=1); m = np.array(m)
    rim = m & ~N.binary_erosion(m); c[rim] = (8,6,10)
    ys, xs = np.where(m); return np.dstack([c, m*255]).astype('uint8')[ys.min():ys.max()+1, xs.min():xs.max()+1]

def over(img, s, x, y):
    for j in range(s.shape[0]):
        for i in range(s.shape[1]):
            if s[j,i,3] and 0 <= y+j < img.shape[0] and 0 <= x+i < img.shape[1]: img[y+j,x+i] = s[j,i]
def dot(img, x, y, c):
    if 0 <= y < img.shape[0] and 0 <= x < img.shape[1]: img[y,x] = (*c, 255)
def box(img, x, y, w, h, c): img[max(y,0):y+h, max(x,0):x+w] = (*c, 255)
def star(img, x, y, n, c=GOLD):
    for d in range(-n, n+1): dot(img, x+d, y, c if abs(d) < n else LO); dot(img, x, y+d, c if abs(d) < n else LO)
    dot(img, x, y, HI)

W, H = 168, 124            # figür ve tablo
CX, TOP = 84, 98           # orta, tablonun üst kenarı
BW, BH = 148, 25
def cloak(img):
    """Omuzlar: 2. görseldeki pelerinin renkleriyle, ortadaki tokaya sarkan kıvrımlar."""
    cols = [hx(c) for c in ('0b080c','1d161c','31262c','4a3b3b','6d5b45','a8925c')]
    r = np.random.RandomState(5); wob = N.gaussian_filter1d(r.randn(2, 90), 4, axis=1)*5
    top = lambda s: 61 + 11*(s/64)**2.2
    for y in range(58, TOP+1):
        for x in range(CX-68, CX+69):
            s = abs(x-CX); t = y-top(s); out = 64+min((y-70)*.25, 4)
            if t < 0 or s > out: continue
            u = y + s*.34 + wob[int(x > CX)][s]*.55 + 30; n, f = divmod(u, 6.5)
            fade = s/64 + ((n*7) % 5)*.12
            q = 0 if f < 1 else 5 if f < 2 and fade > .45 and np.sin(s*.21+n*2.1) > -.2 else 4 if f < 2.6 else 3 if f < 3.8 else 2 if f < 5.2 else 1
            if q == 4 and (x*3+int(n)*5) % 7 < 2 or s < 16: q -= 1
            if t < 1 or s > out-1: q = 0
            elif t < 2 and s > 22: q = 5
            dot(img, x, y, cols[max(q, 0)])
def brooch(img, x, y):
    for j in range(-6, 7):
        for i in range(-6, 7):
            d = np.hypot(i, j)
            if d < 6.4: dot(img, x+i, y+j, (8,6,10) if d > 5.3 else GOLD if d > 3.9 else LO if d > 2.9 else HI if i+j < -1 else hx('d9a02a'))
def board():
    img = np.zeros((H, W, 4), 'uint8')
    # Işık: tablonun ve başın arkasında altın hale
    yy, xx = np.mgrid[0:H, 0:W]
    ring = np.hypot(xx-CX, yy-44)
    for r, c in ((39.5, GOLD), (38.5, LO)): img[np.abs(ring-r) < .55] = (*c, 255)
    inner = (ring < 38) & ((1-ring/46)*.55 > np.tile(BAYER, (H//4+1, W//4+1))[:H,:W]); img[inner] = (*hx('6b4706'), 255)
    img[(ring < 38) & ~inner] = (*hx('2a1b04'), 255)
    for d in range(-6, 7):
        for x, y in ((CX, 4+d), (CX-39+d, 44), (CX+39+d, 44)): dot(img, x, y, HI if abs(d) < 3 else GOLD if abs(d) < 5 else LO)
    for x, y, n in ((38,14,2),(131,16,2),(27,30,1),(142,34,1),(50,4,1),(118,3,1)): star(img, x, y, n)
    cloak(img)
    # Huginn solda, Muninn sağda; ikisi de dışarıyı gözler
    h, m = sprite(0,1)[:, ::-1], sprite(1,1)
    foot = 73
    over(img, h, CX-27-h.shape[1], foot-h.shape[0]); over(img, m, CX+27, foot-m.shape[0])
    o = head(); brooch(img, CX-1, 80); over(img, o, CX-o.shape[1]//2, 9)
    # Tablo
    x0 = CX-BW//2; x1 = x0+BW
    sub = np.zeros((BH, BW)); v = np.mgrid[0:BH, 0:BW]
    edge = np.abs(v[1]-BW/2)/(BW/2)
    hill = BH-4-(3+4*np.abs(np.sin(v[1]/13+.6))*edge+2*np.sin(v[1]/4.1)*edge)
    glow = np.clip(.10+.42*edge**2+.5*np.exp(-np.abs(v[0]-hill)/2.2)*edge, 0, 1)
    cols = [hx(c) for c in ('171003','2a1c05','4a3208','7a530c','b8800f','ffd23a')]
    q = np.clip((glow*5+np.tile(BAYER, (BH//4+1, BW//4+1))[:BH,:BW]*.8).astype(int), 0, 5); q[v[0] > hill+1] = 0
    img[TOP:TOP+BH, x0:x1, :3] = np.array(cols)[q]; img[TOP:TOP+BH, x0:x1, 3] = 255
    for y, c in ((-1,LO),(0,GOLD),(1,GOLD),(2,LO),(BH-3,LO),(BH-2,GOLD),(BH-1,GOLD)): box(img, x0, TOP+y, BW, 1, c)
    for x, c in ((0,GOLD),(1,LO)): box(img, x0+x, TOP, 1, BH, c); box(img, x1-1-x, TOP, 1, BH, c)
    # Köşe halkaları ve yan sivri süsler
    for cx, sx in ((x0, 1), (x1-1, -1)):
        for cy, sy in ((TOP, 1), (TOP+BH-1, -1)):
            for i, j in ((-1,-1),(0,-1),(1,-1),(2,-1),(3,-1),(-1,0),(-1,1),(-1,2),(-1,3),(4,0),(5,1),(5,2),(0,4),(1,5),(2,5),(3,4),(4,3)): dot(img, cx+sx*i, cy+sy*j, GOLD)
            for i, j in ((1,3),(2,2),(3,1)): dot(img, cx+sx*i, cy+sy*j, DARK)
        cy = TOP+BH//2
        for n in range(1, 8):
            for d in range(-(max(0, 5-2*n)), max(0, 5-2*n)+1): dot(img, cx-sx*n, cy+d, GOLD)
            dot(img, cx-sx*n, cy, HI if n < 4 else GOLD if n < 6 else LO)
        star(img, cx+sx*20, cy, 4); dot(img, cx+sx*20, cy, DARK)
        box(img, min(cx+sx*6, cx+sx*13), cy, 8, 1, LO)
    return img
def glow(img, pad, power, r):
    """Şeklin çevresine kendi altın renginde, basamaklı ve hafif bir ışık."""
    img = np.pad(img, ((pad,pad),(pad,pad),(0,0))); a = img[...,3] > 0
    g = np.maximum(N.gaussian_filter(a.astype(float), r), .8*N.gaussian_filter(a.astype(float), r/2.5))
    h, w = a.shape; yy, xx = np.mgrid[0:h, 0:w]; side = np.minimum.reduce([yy, xx, h-1-yy, w-1-xx])
    al = np.round(np.clip(g*power*np.clip(side/4, 0, 1), 0, 1)*14)/14*255
    out = np.dstack([np.full((h,w), GOLD[0]), np.full((h,w), GOLD[1]), np.full((h,w), GOLD[2]), al]).astype('uint8'); out[a] = img[a]; return out
def knob():
    """Puan çubuğunun solundaki halkalı küçük baş."""
    n = 37; img = np.zeros((n, n, 4), 'uint8'); yy, xx = np.mgrid[0:n, 0:n]; r = np.hypot(xx-18, yy-18)
    img[r < 16] = (*hx('2a1b04'), 255); img[np.abs(r-16) < .6] = (*GOLD, 255)
    for d in range(3): 
        for x, y in ((18,d),(18,36-d),(d,18)): dot(img, x, y, GOLD)
    o = Image.fromarray(head()); w = 29; hgt = round(o.height*w/o.width)
    a = np.array(o).astype(float); al = a[...,3:]/255
    pm = Image.fromarray((a[...,:3]*al).astype('uint8')).resize((w, hgt), Image.BOX); al = np.array(Image.fromarray((al[...,0]*255).astype('uint8')).resize((w, hgt), Image.BOX))/255.
    c = np.array(pm)/np.maximum(al, .01)[...,None]; c = np.clip((c-92)*1.35+104, 0, 255)
    s = np.dstack([c, (al > .5)*255]).astype('uint8'); over(img, s, 4, 2); return img
if __name__ == '__main__':
    for n, f in (('odin', glow(board(), 12, .5, 5)), ('odin_kucuk', glow(knob(), 5, .55, 2.6))): Image.fromarray(f).save(OUT+n+'.png', optimize=True); print(n, f.shape)
