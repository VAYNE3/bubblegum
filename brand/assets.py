import numpy as np, subprocess, os
from PIL import Image, ImageDraw, ImageFilter
H='../handy/src-tauri/'; icon=Image.open('icon.png').convert('RGBA'); mark=Image.open('mark.png').convert('RGBA')
L=Image.LANCZOS
for n,s in (('32x32',32),('64x64',64),('128x128',128),('128x128@2x',256),('icon',512),('logo',1024)): icon.resize((s,s),L).save(H+f'icons/{n}.png')
for s in (30,44,71,89,107,142,150,284,310): icon.resize((s,s),L).save(H+f'icons/Square{s}x{s}Logo.png')
icon.resize((50,50),L).save(H+'icons/StoreLogo.png')
icon.save(H+'icons/icon.ico',sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(256,256)])
icon.save(H+'icons/icon.icns')
m=mark.crop(mark.getbbox()); side=max(m.size); sq=Image.new('RGBA',(side,side)); sq.paste(m,((side-m.width)//2,(side-m.height)//2)); sq.save('mark-tight.png')
os.makedirs('../handy/src/assets/brand',exist_ok=True); sq.resize((560,560),L).save('../handy/src/assets/brand/gum.webp',quality=90,method=6)
# menu bar glyphs: the bubble's silhouette at 8x
K=8;N=64*K
def sil(size,dx=0,dy=0):
    a=sq.getchannel('A').resize((size*K,size*K),L); c=Image.new('L',(N,N)); c.paste(a,((N-size*K)//2+dx*K,(N-size*K)//2+dy*K)); return np.asarray(c)/255.
def ell(cx,cy,rx,ry,rot=0):
    im=Image.new('L',(N,N)); ImageDraw.Draw(im).ellipse([ (cx-rx)*K,(cy-ry)*K,(cx+rx)*K,(cy+ry)*K],fill=255); return np.asarray(im.rotate(rot,center=(cx*K,cy*K)))/255.
def bar(cx,h,w=4.6,cy=29):
    im=Image.new('L',(N,N)); ImageDraw.Draw(im).rounded_rectangle([(cx-w/2)*K,(cy-h/2)*K,(cx+w/2)*K,(cy+h/2)*K],radius=w/2*K,fill=255); return np.asarray(im)/255.
full=sil(56)
inner=np.asarray(Image.fromarray((full*255).astype('uint8')).filter(ImageFilter.GaussianBlur(4.3*K)))/255.
inner=np.clip((inner-.80)*14,0,1)
shine=ell(26,20,6.2,3.1,28)
G={'idle':np.clip(full-inner,0,1)+shine*inner,
   'recording':full*(1-np.clip(bar(23,11)+bar(32,21)+bar(41,13),0,1)),
   'transcribing':full*(1-np.clip(ell(22,29,3.4,3.4)+ell(33,29,3.4,3.4)+ell(44,29,3.4,3.4),0,1))}
G['idle_warning']=np.clip(full-inner,0,1)+np.clip(bar(33,15,5,25)+ell(33,38,3,3),0,1)
def out(a,rgb,name):
    al=Image.fromarray((np.clip(a,0,1)*255).astype('uint8')).resize((64,64),L); im=Image.new('RGBA',(64,64),rgb+(0,)); im.putalpha(al); im.save(H+'resources/'+name)
for k,a in G.items(): out(a,(255,255,255),f'tray_{k}.png'); out(a,(0,0,0),f'tray_{k}_dark.png')
gum=sq.resize((60,60),L); base=Image.new('RGBA',(64,64)); base.paste(gum,(2,2)); base.save(H+'resources/handy.png')
def badge(fn,a):
    b=base.copy(); w=Image.new('RGBA',(64,64),(255,255,255,0)); w.putalpha(Image.fromarray((a*255).astype('uint8')).resize((64,64),L)); b.alpha_composite(w); b.save(H+'resources/'+fn)
badge('recording.png',np.clip(bar(23,11)+bar(32,21)+bar(41,13),0,1)); badge('transcribing.png',np.clip(ell(22,29,3.4,3.4)+ell(33,29,3.4,3.4)+ell(44,29,3.4,3.4),0,1)); badge('handy_warning.png',np.clip(bar(33,17,5,25)+ell(33,39,3,3),0,1))
sheet=Image.new('RGBA',(64*8,150),(150,150,155,255))
for i,n in enumerate(['tray_idle','tray_recording','tray_transcribing','tray_idle_warning','tray_idle_dark','handy','recording','transcribing']): im=Image.open(H+f'resources/{n}.png'); sheet.alpha_composite(im,(i*64,8)); sheet.alpha_composite(im.resize((22,22),L),(i*64+20,100))
sheet.save('sheet.png')
