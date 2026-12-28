"""Renders the Bubblegum mark: a glossy gum bubble with a pulled tail (a speech balloon), and the silver app icon. icon.py SIZE"""
import sys, numpy as np, torch
from PIL import Image
torch.set_num_threads(3)
S=int(sys.argv[1]); AA=2; N=S*AA
F=torch.float32
def V(*a): return torch.tensor(a,dtype=F)
norm=lambda v: v/ v.norm(dim=-1,keepdim=True).clamp_min(1e-6)
smooth=lambda a,b,x:(lambda t:t*t*(3-2*t))(((x-a)/(b-a)).clamp(0,1))
def smin(a,b,k):
    h=(.5+.5*(b-a)/k).clamp(0,1); return b+(a-b)*h-k*h*(1-h)
C=V(.04,.085,0.); R=.61
def sdf(p):
    q=p-C; q=q*V(1.0,1.025,1.0)          # a hair flatter than a ball: it is soft
    ball=q.norm(dim=-1)-R
    # the pulled tail: a cone of shrinking spheres along a curve
    t=torch.linspace(0,1,14); P0,P1,P2=V(-.22,-.24,0),V(-.36,-.46,.03),V(-.53,-.56,.05)
    pts=((1-t)**2)[:,None]*P0+(2*t*(1-t))[:,None]*P1+(t**2)[:,None]*P2; rad=.20*(1-t)**.9+.058
    ds=[]
    for i in range(13):
        ab=pts[i+1]-pts[i]; h=(((p-pts[i])@ab)/(ab@ab)).clamp(0,1)
        ds.append((p-(pts[i]+h[...,None]*ab)).norm(dim=-1)-(rad[i]+(rad[i+1]-rad[i])*h))
    tail=-torch.logsumexp(-42*torch.stack(ds),0)/42+.02
    k=.22; h=(k-(ball-tail).abs()).clamp_min(0)/k
    return torch.minimum(ball,tail)-h*h*h*k/6
def render(scale,off):
    y,x=torch.meshgrid(torch.linspace(1,-1,N),torch.linspace(-1,1,N),indexing='ij')
    o=torch.stack([x/scale-off[0],y/scale-off[1],torch.full_like(x,2.)],-1).reshape(-1,3)
    d=V(0,0,-1.); t=torch.zeros(len(o)); near=torch.full((len(o),),9.); idx=torch.arange(len(o))
    keep=(o[:,:2].norm(dim=-1)<1.0); idx=idx[keep]
    for _ in range(56):
        p=o[idx]+t[idx,None]*d; s=sdf(p); near[idx]=torch.minimum(near[idx],s); t[idx]+=s*.85
        idx=idx[(s>4e-4)&(t[idx]<3.4)]
        if not len(idx): break
    hit=near<4e-3; h=hit.nonzero()[:,0]; p=o[h]+t[h,None]*d; e=2e-3
    n=norm(torch.stack([sdf(p+e*a)-sdf(p-e*a) for a in torch.eye(3)],-1))
    v=V(0,0,1.); nv=(n@v).clamp(0,1); r=2*(n@v)[:,None]*n-v
    key=norm(V(-.45,.8,.55)); ndl=n@key
    wrap=((ndl+.75)/1.75).clamp(0,1)
    deep=V(.93,.34,.60); mid=V(1.,.58,.775); pale=V(1.,.80,.895)
    col=deep+(mid-deep)*smooth(.05,.62,wrap)[:,None]; col=col+(pale-col)*(smooth(.55,1.,wrap)*.8)[:,None]
    # light passing through the thin wall: glows opposite the key
    through=smooth(.15,1.,(n@norm(V(.5,-.75,.35))).clamp(0,1)); col=col+(V(1.,.70,.80)-col)*(through*.62)[:,None]
    rim=(1-nv)**3; col=col+(V(1.,.90,.95)-col)*(rim*.55)[:,None]
    # studio: one tall softbox top left, a strip on the right, the silver floor
    def box(c,w,hh,soft):
        c=norm(V(*c)); ux=norm(torch.linalg.cross(V(0,1.,0),c)); uy=torch.linalg.cross(c,ux)
        f=r@c; a=(r@ux)/f.clamp_min(1e-3); b=(r@uy)/f.clamp_min(1e-3); rr=.42*min(w,hh)
        qx=(a.abs()-w+rr).clamp_min(0); qy=(b.abs()-hh+rr).clamp_min(0)
        return (1-smooth(-soft,soft,(qx*qx+qy*qy).sqrt()-rr))*(f>0)
    fres=.05+.95*(1-nv)**5
    glare=box((-.62,.86,.62),.34,.20,.05); strip=box((.95,.12,.10),.07,.55,.10); fill=box((-.62,.86,.62),.9,.75,.6)
    col=col+(1-col)*(glare*.90)[:,None]; col=col+(1-col)*(strip*.42)[:,None]; col=col+(1-col)*(fill*.16)[:,None]
    floor=smooth(-.1,-.9,r[:,1]); col=col+(V(.93,.93,.96)-col)*(floor*fres*1.4).clamp(0,.5)[:,None]
    out=torch.zeros(N*N,4); out[h,:3]=col.clamp(0,1); out[h,3]=1
    out[:,:3]*=out[:,3:]
    return out.reshape(N,N,4)
def down(a): return a.reshape(S,AA,S,AA,-1).mean((1,3))
def blur(m,s):
    k=torch.arange(-int(3*s),int(3*s)+1,dtype=F); k=torch.exp(-k*k/(2*s*s)); k/=k.sum(); m=m[None,None]; c=len(k)//2
    m=torch.nn.functional.conv2d(m,k[None,None,None],padding=(0,c)); return torch.nn.functional.conv2d(m,k[None,None,:,None],padding=(c,0))[0,0]
def save(a,f):
    rgb=torch.where(a[...,3:]>1e-4,a[...,:3]/a[...,3:].clamp_min(1e-4),0*a[...,:3]); im=torch.cat([rgb,a[...,3:]],-1)
    im=(im*255+(torch.rand(S,S,1)-.5)*.9).clamp(0,255).round().byte().numpy(); im[a[...,3].numpy()<1e-3]=0; Image.fromarray(im).save(f)
mark=down(render(1.30,(.045,.0))); save(mark,'mark.png')
# the plate: 824/1024, Apple's continuous corners approximated by a superellipse-cornered box
y,x=torch.meshgrid(torch.linspace(-512,512,S),torch.linspace(-512,512,S),indexing='ij'); px=1024/S
def plate(h,rad,p=2.55):
    qx=(x.abs()-h+rad).clamp_min(0)/rad; qy=(y.abs()-h+rad).clamp_min(0)/rad
    return ((qx**p+qy**p)**(1/p)-1)*rad + torch.maximum(x.abs(),y.abs()).sub(h).clamp_max(0)*0
d=plate(412,226); A=(.5-d/px).clamp(0,1)
inside=torch.maximum(x.abs(),y.abs())<=412; A=A*inside
g=((y+412)/824).clamp(0,1)[...,None]
bg=V(.985,.986,.992)+(V(.775,.785,.812)-V(.985,.986,.992))*(g**1.25)
glow=torch.exp(-(((x+130)/330)**2+((y+210)/260)**2))[...,None]; bg=bg+(1-bg)*glow*.55
band=torch.exp(-(((x*.42+y-170)/70)**2))[...,None]; bg=bg+(1-bg)*band*.20                # one soft sheen, like brushed silver
edge=smooth(0,5,-d)[...,None]; bg=bg*edge+(1-edge)*(V(1,1,1.)*(1-g)+V(.70,.71,.74)*g)
icon=torch.cat([bg*A[...,None],A[...,None]],-1)
obj=down(render(.93,(.045,.0)))
sh=torch.roll(obj[...,3],(int(46*S/1024),int(10*S/1024)),(0,1)); sh1=blur(sh,34*S/1024); sh2=blur(torch.roll(obj[...,3],int(14*S/1024),0),10*S/1024)
k=((sh1*.42+sh2*.16)*A)[...,None]; icon[...,:3]=icon[...,:3]*(1-k)+V(.62,.20,.40)*k*A[...,None]
icon=obj+icon*(1-obj[...,3:])
drop=blur(torch.roll(A,int(12*S/1024),0),13*S/1024)*.30
base=torch.zeros(S,S,4); base[...,3]=drop; icon=icon+base*(1-icon[...,3:]); save(icon,'icon.png')
