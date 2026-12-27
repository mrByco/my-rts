"""Render a standalone porter trial and compare it under two lighting setups."""
from math import sin, cos, pi, sqrt
from PIL import Image, ImageDraw, ImageFont

S = 3
skin = (255,181,114)
hair = (166,76,19)
blue = (31,108,235)
boot = (99,47,23)
cloth = (239,213,147)

def render(d, frame, matte=True):
    surfaces = {}
    im = Image.new("RGBA",(32*S,34*S))
    zbuf = [-100.]*(32*34*S*S)
    a = d*pi/4
    c,s = cos(a),sin(a)
    def ball(x,y,h,w,r,col):
        # Forward, lateral and vertical coordinates projected onto the map.
        depth = s*x+c*y
        u,v = 16+c*x-s*y, 30+depth*.39-h*.92
        z = depth*.92+h*.39
        for j in range(max(0,int((v-r)*S)),min(34*S,int((v+r)*S)+1)):
            ny = (v-(j+.5)/S)/r
            for i in range(max(0,int((u-w)*S)),min(32*S,int((u+w)*S)+1)):
                nx = ((i+.5)/S-u)/w
                nz2 = 1-nx*nx-ny*ny
                if nz2<=0: continue
                nz = sqrt(nz2)
                k = j*32*S+i
                if z+w*nz < zbuf[k]: continue
                zbuf[k] = z+w*nz
                light = max(0,-.52*nx+.74*ny+.42*nz)
                if matte:
                    surfaces[i,j] = (col,nx,ny,nz)
                    continue
                im.putpixel((i,j),tuple(min(255,int(b*(.39+.78*light)+24*light**8)) for b in col))
    work = frame>=16
    t = frame*pi/(4 if work else 8)
    reach = (1-cos(t))/2 if work else 0
    bob = .85*cos(t)**2 if not work else -1.6*reach
    lean = .55+2*reach
    for side in (-1,1):
        stride = side*sin(t) if not work else side*.25
        lift = max(0,side*cos(t)) if not work else 0
        y = side*2.15
        x = 4.3*stride
        ball(x*.48+lift,y,7+bob,2.1,3.55,cloth)
        ball(x*.8,y,4.2+lift*2,1.84,2.6,boot)
        ball(x+1,y,1.65+lift*2,2.33,1.64,(77,38,19))
        swing = -stride*4.6 if not work else 2+4*reach
        ball(lean,side*4,15.7+bob,2.28,2.53,blue)
        ball(.36*swing+.45*lean,side*4.65,13.3+bob+reach,1.59,2.16,skin)
        ball(swing*.72+.55,side*4.8,11.7+bob+reach*2+stride**2,1.48,1.95,skin)
        ball(swing+1.24,side*4.8,10.45+bob+stride**2*2+reach*4,1.82,1.86,skin)
    ball(0,0,10+bob,4.5,2.85,blue)
    ball(.2,0,12+bob,4.52,1.72,boot)
    ball(4.5,0,11.5+bob,.99,.87,(254,177,44))
    ball(lean,0,15.2+bob,4.53,4.05,blue)
    ball(lean+.5,0,18.1+bob,3.7,1.67,(255,196,38))
    x,h = lean+1,22.1+bob
    ball(x,0,h,4.12,4.36,skin)
    ball(x+4,0,h-.65,1.47,1.31,(249,149,83))
    for side in (-1,1):
        ball(x+3.68,side*1.72,h+.53,.79,1.02,(53,26,13))
        ball(x-.55,side*3.94,h,1,1.36,skin)
        ball(x-1.6,side*2.72,h+1.8,2,2.38,hair)
    ball(x-2,0,h+1.22,3.51,4.23,hair)
    ball(x-.3,0,h+3.25,4.44,2.99,(195,94,19))
    ball(x+2.35,-1,h+3,2.62,1.72,(212,111,25))
    # Trace towards the sun in the supersampled depth buffer.
    for (i,j),(color,nx,ny,nz) in surfaces.items():
        depth = zbuf[j*32*S+i]
        shadow = 0.
        for step in (2,4,6,9,12,16,20,25,30):
            u,v = i-round(.78*step),j-step
            if min(u,v)<0:
                break
            gap = zbuf[v*32*S+u]-depth-.68*step/S
            shadow = max(shadow,min(1.,(gap-.37)*1.3))
        diffuse = max(0.,-.56*nx+.72*ny+.41*nz)
        sun = min(1.,diffuse*1.35)**.85 * (1.-.77*shadow)
        ambient = (.29+.07*ny)*(1.-.28*shadow)
        # Warm direct light and cool skylight, with a matte cloth finish.
        rgb = tuple(min(255,round(b*(ambient*sky+sun*key)))
                    for b,sky,key in zip(color,(.95,1.,1.24),(1.05,.99,.88)))
        im.putpixel((i,j),rgb)
    return im.resize((32,34),Image.Resampling.BOX)

old = Image.new("RGBA",(768,272))
new = Image.new("RGBA",old.size)
for d in range(8):
    for f in range(24):
        old.paste(render(d,f,False),(32*f,34*d))
        new.paste(render(d,f),(32*f,34*d))
assert old.getchannel("A").tobytes() == new.getchannel("A").tobytes()
new.save("porter-matte.png")
frames=[]
font = ImageFont.truetype("DejaVuSans.ttf",16)
for f in range(16):
    out = Image.new("RGB",(576,318),"#20291f")
    draw=ImageDraw.Draw(out)
    for k,sheet in enumerate((old,new)):
        x=16+k*280
        draw.text((x,10),["Korábbi fény","Matt, mélyebb árnyék"][k],font=font)
        for n,d in enumerate((1,0,2,3,4,5,6,7,0)):
            scale=6 if n==0 else 1
            u,v=(x+36,39) if n==0 else (x+4+32*(n-1),267)
            tile=Image.new("RGB",(32,34),"#839539")
            pen=ImageDraw.Draw(tile)
            pen.ellipse((9,27,27,32),fill="#44511c")
            sprite=sheet.crop((32*f,34*d,32*f+32,34*d+34))
            tile.paste(sprite,mask=sprite)
            out.paste(tile.resize((32*scale,34*scale),0),(u,v))
    frames.append(out)
frames[13].save("porter-light.png")
frames[0].save("porter-light.gif",save_all=True,append_images=frames[1:],duration=70,loop=0)
