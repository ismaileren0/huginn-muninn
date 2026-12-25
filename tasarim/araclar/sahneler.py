"""Arayüz sahneleri ve dokuları: Huginn'in gece kulesi, Muninn'in mumlu arşivi.
Her sahne 4 karelik; kareler alt alta dizilir. 1 piksel = 1 sanat pikseli."""
import sys, random, numpy as np
from PIL import Image
from scipy import ndimage as N
SRC, OUT = 'tasarim/Huginn ve Muninn Pixel Kuş Sayfası.png', 'assets/ui/'
hx = lambda s: tuple(int(s[i:i+2],16) for i in (0,2,4))
BAYER = np.array([[0,8,2,10],[12,4,14,6],[3,11,1,9],[15,7,13,5]])/16
FR = 4

def hero(x0,y0,x1,y1,k=4):
    a = np.array(Image.open(SRC).convert('RGB')).astype(int)[y0:y1,x0:x1]
    # Siyah kontur ya da parlak tüy ucu duvar sayılır; aradaki küçük boşluklar kapatılır.
    wall = N.binary_dilation((a.sum(2) <= 20) | (a.max(2) > 78), np.ones((3,3)), iterations=2)
    l,_ = N.label(np.pad(~wall,1,constant_values=True)); m = (l != l[0,0])[1:-1,1:-1]
    m = N.binary_erosion(m, np.ones((3,3)), iterations=2, border_value=1); m = N.binary_opening(m, np.ones((7,7))); l,n = N.label(m); m = l == 1+np.argmax(N.sum(m,l,range(1,n+1))); m = N.binary_fill_holes(m)
    h,w = a.shape[0]//k, a.shape[1]//k
    c = np.median(a[:h*k,:w*k].reshape(h,k,w,k,3).swapaxes(1,2).reshape(h,w,-1,3),axis=2)
    al = m[:h*k,:w*k].reshape(h,k,w,k).mean((1,3)) > .5
    return np.dstack([c,al*255]).astype('uint8')
def sprite(row, col, k=3):
    a = np.array(Image.open('tasarim/kuzgunlar.png').convert('RGBA'))[row*248:row*248+248, col*232:col*232+232]
    a = a[1::k,1::k]; ys,xs = np.where(a[...,3]>0); return a[ys.min():ys.max()+1, xs.min():xs.max()+1]
def put(img, spr, x, y):
    for j in range(spr.shape[0]):
        for i in range(spr.shape[1]):
            if spr[j,i,3] and 0 <= y+j < img.shape[0] and 0 <= x+i < img.shape[1]: img[y+j,x+i] = spr[j,i,:3]
def rect(img,x,y,w,h,c): img[max(y,0):max(y+h,0),max(x,0):max(x+w,0)] = hx(c)
def ramp(img, v, cols):
    """0..1 değerini renk basamaklarına titreşimli (dither) geçişle boyar."""
    h,w = v.shape; b = np.tile(BAYER,(h//4+1,w//4+1))[:h,:w]
    i = np.clip((v*(len(cols)-1)+b).astype(int),0,len(cols)-1); img[:] = np.array([hx(c) for c in cols])[i]

def night(w,h,f,bird,bx,by):
    img = np.zeros((h,w,3),'uint8'); yy,xx = np.mgrid[0:h,0:w]
    ramp(img, yy/h, ['070b16','0a1322','0d1c2e','11283a','173747'])
    r = random.Random(7)
    for _ in range(w*h//190):
        x,y = r.randrange(w), r.randrange(int(h*.7)); p = r.randrange(FR); c = ['3d5a6e','6d93a3','d8f4f2'][r.randrange(3)]
        rect(img,x,y,1,1,'24384a' if p == f else c)
    # kuzey ışıkları
    for base,amp,ln,cols in ((h*.40,6,h*.30,('15484f','1f6b6c','37a39c')),(h*.26,5,h*.2,('143f50','1b5a6b','2c8590'))):
        for x in range(w):
            y0 = base+amp*np.sin(x/19+base+f*.35)+3*np.sin(x/7.3+f*.6); L = ln*(.55+.45*np.sin(x/11+base+f*.5))
            for y in range(int(y0-L),int(y0)+1):
                t = 1-(y0-y)/max(L,1)
                if 0 <= y < h and t*.95 > BAYER[y%4,x%4]: img[y,x] = hx(cols[min(2,int(t*3))])
    # ay
    mx,my = int(w*.46),int(h*.24)
    for y in range(-8,9):
        for x in range(-8,9):
            if x*x+y*y <= 62 and (x-4)**2+(y+3)**2 > 50: rect(img,mx+x,my+y,1,1,'e6f3ea' if x+y < -5 else 'b4d3cf')
    # dağlar
    for col,edge,base,a in (('10222f','1c3a49',h*.66,9),('0b1722','142b38',h*.76,7)):
        p = [base+a*np.sin(x/17+base)+a*.6*abs(((x+int(base))%26)-13)/6-4 for x in range(w)]
        for x in range(w): rect(img,x,int(p[x]),1,h,col); rect(img,x,int(p[x]),1,1,edge)
    g = h-10
    put(img,bird,bx,by if by is not None else g-bird.shape[0]+1)
    # mazgallı taş duvar
    rect(img,0,g,w,10,'1d303c'); rect(img,0,g,w,1,'4d7380'); rect(img,0,g+1,w,1,'2f4c59'); rect(img,0,h-1,w,1,'0a121a')
    for x in range(0,w,22): rect(img,x+(x*7)%5,g+2,1,8,'0f1c26')
    for x in range(5,w,31): rect(img,x,g+4,3,1,'2b4552'); rect(img,x+14,g+7,2,1,'152733')
    return img

def archive(w,h,f,bird,bx,by):
    img = np.zeros((h,w,3),'uint8'); yy,xx = np.mgrid[0:h,0:w]
    img[:] = hx('140c1a'); r = random.Random(11)
    books = ['5b2f4c','43305f','6a4a2e','2f3557','7a3b3b','4d3f66','35505a','8a6a3a']
    sh = 27; y = h-10-sh*4
    while y < h:
        x = 0
        while x < w:
            bw = r.choice([3,4,4,5,6]); bh = r.randrange(14,22)
            if r.random() < .1: x += r.randrange(4,9); continue
            c = r.choice(books); top = y+sh-3-bh
            rect(img,x,top,bw,bh,c); d = tuple(int(v*.6) for v in hx(c)); l = tuple(min(255,int(v*1.35)) for v in hx(c))
            img[max(top,0):max(y+sh-3,0),min(x+bw-1,w-1)] = d; img[max(top,0):max(y+sh-3,0),x] = l
            if bw > 3 and r.random() < .7: rect(img,x+1,top+3,bw-2,1,'c9a25a'); rect(img,x+1,top+bh-4,bw-2,1,'c9a25a')
            x += bw
        rect(img,0,y+sh-3,w,1,'7a5238'); rect(img,0,y+sh-2,w,2,'3f2822'); y += sh
    # mum ışığı: yakını sıcak, uzağı mor karanlık
    cx,cy = int(w*.42),h-10-22; fl = [0,1.5,-1,.7][f]
    d = np.hypot(xx-cx,(yy-cy)*1.1)/(w*.62+fl*2); v = np.clip(1.12-d,.0,1); q = np.floor(v*5+np.tile(BAYER,(h//4+1,w//4+1))[:h,:w])/5
    k = np.clip(q,.24,1)[...,None]; img[:] = np.clip(img*k*np.array([1.18,1.0,.92])+(1-k)*np.array([16,8,30]),0,255)
    g = h-10
    put(img,bird,bx,by if by is not None else g-bird.shape[0]+1)
    # masa
    rect(img,0,g,w,10,'4a2d24'); rect(img,0,g,w,1,'a87449'); rect(img,0,g+1,w,1,'6e4632'); rect(img,0,h-1,w,1,'1d100e')
    for i in range(0,w,17): rect(img,i,g+4+(i%3),9,1,'3a221c')
    # mum
    rect(img,cx-5,g-2,11,2,'b88a4a'); rect(img,cx-2,g-15,5,13,'e9d9b4'); rect(img,cx+2,g-15,1,13,'b89f78'); rect(img,cx-2,g-13,1,4,'fff3d2'); rect(img,cx,g-17,1,2,'3a2417')
    s = [0,1,0,-1][f]; H = [6,7,5,6][f]
    rect(img,cx-2,g-17-H+3,5,H-4,'e8702a'); rect(img,cx-1,g-18-H+2,3,H-1,'ffb03a'); rect(img,cx+s,g-19-H,1,4,'ffb03a'); rect(img,cx,g-16-H+3,1,H-4,'fff6cf')
    # parşömen tomarı ve hokka
    x = cx-27; rect(img,x,g-5,17,5,'d9bf95'); rect(img,x,g-5,17,1,'f1deb6'); rect(img,x,g-1,17,1,'a37f55'); rect(img,x+7,g-5,3,5,'8d4fd0'); rect(img,x,g-5,2,5,'b8976a'); rect(img,x+15,g-5,2,5,'b8976a')
    return img

def tile(n, base, dark, light, kind):
    r = random.Random(3); img = np.zeros((n,n,3),'uint8'); img[:] = hx(base)
    if kind == 'tas':
        for j,y in enumerate(range(0,n,12)):
            rect(img,0,y,n,1,dark)
            for x in range((j%2)*12,n+12,24): rect(img,x%n,y,1,12,dark); rect(img,(x+1)%n,y+1,7,1,light)
        for _ in range(26): rect(img,r.randrange(n),r.randrange(n),1,1,r.choice([dark,light]))
    else:
        for y in range(0,n,16):
            rect(img,0,y,n,1,dark); rect(img,0,y+1,n,1,light)
            for _ in range(5): rect(img,r.randrange(n),y+3+r.randrange(12),r.randrange(4,14),1,dark)
        rect(img,13,0,1,16,dark); rect(img,37,16,1,16,dark); rect(img,24,32,1,16,dark)
    return img
def save(name, frames): Image.fromarray(np.vstack(frames)).quantize(224,dither=0).convert('RGB').save(OUT+name+'.png',optimize=True)
if __name__ == '__main__':
    H, M = hero(215,45,695,465), hero(845,45,1330,465)
    print(H.shape, M.shape)
    save('h_buyuk',[night(275,96,f,H,275-H.shape[1]-14,6) for f in range(FR)])
    save('m_buyuk',[archive(275,96,f,M,275-M.shape[1]-6,6) for f in range(FR)])
    h, m = sprite(0,0), sprite(1,13)[:, ::-1]
    save('h_kucuk',[night(232,74,f,h,232-h.shape[1]-26,None) for f in range(FR)])
    save('m_kucuk',[archive(232,74,f,m,232-m.shape[1]-26,None) for f in range(FR)])
    Image.fromarray(tile(48,'101a24','0b131b','152330','tas')).save(OUT+'h_doku.png')
    Image.fromarray(tile(48,'21141f','180e18','2b1b28','ahsap')).save(OUT+'m_doku.png')
    # Hikâye parşömeni ve bilgi kartı için küçük portreler
    for n, box in (('h_kart',(215,45,695,465)),('m_kart',(845,45,1330,465))):
        Image.fromarray(hero(*box,k=7)).save(OUT+n+'.png',optimize=True)
