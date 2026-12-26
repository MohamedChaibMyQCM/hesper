"""Draw the Android icons from the Hesper mark. Run inside the prepared app folder; needs Pillow."""
from PIL import Image,ImageDraw,ImageFont
R='app/src/main/'
def mark(h,mono=False):
    S=4; k=h*S/697; w=round(468*k); H=h*S
    im=Image.new('RGBA',(w,H),(236,238,246,0)); d=ImageDraw.Draw(im); c=(236,238,246,255)
    d.rectangle([0,0,88*k,H],fill=c); d.rectangle([380*k,0,w,H],fill=c)
    r=82*k; n=int(2*r); g=Image.new('RGBA',(n,n)); a,b=(244,114,182),(251,146,60)
    g.putdata([tuple(round(a[i]+(b[i]-a[i])*(x+y)/(2*n-2)) for i in range(3))+(255,) for y in range(n) for x in range(n)])
    m=Image.new('L',(n,n),0); ImageDraw.Draw(m).ellipse([0,0,n-1,n-1],fill=255)
    im.paste(g,(round(234*k-r),round(H/2-r)),m)
    return im.resize((max(1,round(w/S)),h),Image.LANCZOS)
def bg(w,h):
    im=Image.new('RGB',(w,h)); P=[(0,(58,29,51)),(.5,(18,14,30)),(1,(7,8,14))]; px=[]
    for y in range(h):
        for x in range(w):
            t=min(1,(((x-.22*w)**2+(y-h)**2)**.5)/(1.05*max(w,h)))
            (p,a),(q,b)=(P[0],P[1]) if t<.5 else (P[1],P[2]); u=(t-p)/(q-p)
            px.append(tuple(round(a[i]+(b[i]-a[i])*u) for i in range(3)))
    im.putdata(px); return im.convert('RGBA')
def put(im,m,cx=.5): im.alpha_composite(m,(round(im.width*cx-m.width/2),round((im.height-m.height)/2))); return im
def rounded(im,r):
    S=4; m=Image.new('L',(im.width*S,im.height*S),0); ImageDraw.Draw(m).rounded_rectangle([0,0,m.width-1,m.height-1],r*S,fill=255); im.putalpha(m.resize(im.size,Image.LANCZOS)); return im
for d,n in dict(m=48,h=72,xh=96,xxh=144,xxxh=192).items():
    p=R+f'res/mipmap-{d}dpi/ic_launcher'
    rounded(put(bg(n,n),mark(round(n*.505))),n*.219).save(p+'.png')
    f=round(n*2.25); put(Image.new('RGBA',(f,f),(0,0,0,0)),mark(round(f*.36))).save(p+'_foreground.png')
put(bg(512,512),mark(259)).save(R+'ic_launcher-web.png')
b=put(bg(320,180),mark(72)); b.save(R+'res/drawable-xhdpi/atv_banner.png')
