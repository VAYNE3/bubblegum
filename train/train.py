"""Fine-tune fa.tzf on corrected clips along fixed TDT paths, distilling from the frozen base. train.py OUT EPOCHS K [resume minutes cap]"""
import sys,json,glob,os,time,math,random,numpy as np,torch,tzf,copy
from zap import *
D=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../data/ney'); BASE=os.path.join(D,'../../models/fa.tzf')
out,ep_n,K=sys.argv[1],float(sys.argv[2]),float(sys.argv[3]); SEC=float(os.environ.get('SEC',48)); random.seed(1); np.random.seed(1); torch.manual_seed(1)
def items(split,skip=()):
    R=[]
    for f in sorted(glob.glob(f'{D}/{split}/*.ali.json')):
        raw=np.memmap(f.replace('.ali.json','.i16'),'<i2','r'); ref={m['id']:m['t'] for m in json.load(open(f.replace('.ali','')))}
        A={l['id']:l for l in json.load(open(f.replace('.ali.','.ali16.')))}
        R+=[dict(l,raw=raw,p16=A[l['id']]['p']) for l in json.load(open(f)) if l['id'] in A and l['s']>-3 and A[l['id']]['s']>-3 and ref[l['id']] not in skip]
    return R
ht={m['t'] for s in('test','validation') for f in glob.glob(f'{D}/{s}/000??.json') for m in json.load(open(f))}
def batches(R):
    R=sorted(R,key=lambda l:l['n']+random.random()*8000); B=[[]]
    for l in R:
        if B[-1] and (len(B[-1])+1)*l['n']>SEC*16000: B.append([])
        B[-1].append(l)
    random.shuffle(B); return B
def noise(n):
    a=random.random()*1.2; f=torch.fft.rfft(torch.randn(n)); f=f/torch.arange(1,len(f)+1).float().pow(a/2); x=torch.fft.irfft(f,n); return x/x.std()
def wave(l,aug):
    x=torch.tensor(l['raw'][l['o']:l['o']+l['n']].astype('f4')/32768)
    if aug:
        x=x*10**(random.uniform(-14,6)/20)
        if random.random()<.5: x=x+noise(len(x))*x.std()*10**(-random.uniform(8,30)/20)
        x=x.clamp(-1,1)
    return x
def pad(F): n=torch.tensor([len(f) for f in F]); W=-(-int(n.max())//96)*96+8; F=F+[F[-1]]*(-len(F)%2 if len(F)>4 else 0); return torch.stack([torch.cat([f,f[-1:].expand(W-len(f),-1)]) for f in F]).to(dev),torch.tensor([len(f) for f in F]).to(dev)
def points(b,c):
    I=[(i,t,u,l['y'][u] if k else 0,d) for i,l in enumerate(b) for t,u,k,d in l['p16' if c else 'p']]; y=[[0]*6+l['y'] for l in b]; N=len(I); I+=[I[-1]]*(-N%256)
    ctx=torch.tensor([y[i][u:u+6] for i,_,u,_,_ in I],device=dev); I=torch.tensor(I,device=dev); return I[:,0],I[:,1],ctx,I[:,3],I[:,4],(torch.arange(len(I),device=dev)<N).float()
def heads(z,e,bi,ti,ctx): a,d=z.joint(z.lin(e[bi,ti],'joiner.encoder_proj'),z.predict(ctx)); return a.log_softmax(-1),d.log_softmax(-1)
def target(lt,y):
    """teacher distribution where it already agrees with the corrected text, the label itself where it doesn't"""
    h=F.one_hot(y,lt.shape[-1]).float(); p=lt.exp(); ok=(p.gather(1,y[:,None])>.3).float(); return ok*(.5*p+.5*h)+(1-ok)*h
def loss(z,b,aug,chunk):
    bi,ti,ctx,y,d,w=points(b,chunk); clean=pad([fbank(wave(l,False)) for l in b])
    with torch.no_grad(): te,_=T.encode(*clean,chunk=chunk); ta,td=heads(T,te,bi,ti,ctx)
    X,n=pad([fbank(wave(l,True)) for l in b]) if aug else clean
    if aug:
        k=torch.ones(X.shape[:2])
        for i in range(len(b)):
            if random.random()<.4: q=random.randint(3,16); s=random.randint(0,max(0,b[i]['n']//160-q)); k[i,s:s+q]=0
        k=k.to(dev)[...,None]; X=X*k+(1-k)*X.mean((1,2),keepdim=True)
    e,_=z.encode(X,n,chunk=chunk); a,dd=heads(z,e,bi,ti,ctx); fx=(ta.gather(1,y[:,None])[:,0].exp()<=.3)
    La=-(target(ta,y)*a).sum(1); Ld=-(target(td,d)*dd).sum(1)
    la=a.gather(1,y[:,None])[:,0]; f=fx.float()*w; fs=f.sum().clamp(min=1); tb=ta.gather(1,y[:,None])[:,0]
    return ((La+.3*Ld)*w).sum()/w.sum(),torch.stack([-(la*w).sum()/w.sum(),-(la*f).sum()/fs,-(tb*f).sum()/fs]).detach()
if __name__=='__main__':
    dev='mps' if torch.backends.mps.is_available() else 'cpu'; m=tzf.load(BASE); T=Zap(m).eval().to(dev); z=Zap(m).to(dev); [p.requires_grad_(False) for p in T.parameters()]
    R=items('train',ht); V=items('validation'); random.shuffle(V); V=batches(V[:200]); n=int(len(batches(R))*ep_n); print(len(R),'clips',sum(l['n'] for l in R)/57.6e6,'h',n,'steps',flush=True)
    P=[p for p in z.parameters()]; rms=[p.detach().pow(2).mean().sqrt().clamp(min=1e-3) for p in P]; M=[torch.zeros_like(p) for p in P]; S=[torch.zeros_like(p) for p in P]
    def val():
        z.eval(); A={}
        with torch.no_grad():
            for c in(0,16):
                r=[loss(z,b,False,c) for b in V]; A[c]=[round(float(np.mean([float(l) for l,_ in r])),4)]+torch.stack([q for _,q in r]).mean(0).cpu().numpy().round(4).tolist()
        z.train(); return A
    def save(tag): tzf.save(z.export(m),f'{out}.{tag}.tzf')
    print('val0',val(),flush=True); t0=time.time(); st=0; ag=[]
    while st<n:
        for b in batches(R):
            lr=K*min(1,(st+1)/60)*(.05+.95*.5*(1+math.cos(math.pi*st/n))); l,q=loss(z,b,True,0 if random.random()<.35 else 16); l.backward()
            with torch.no_grad():
                g=torch.stack([p.grad.norm() if p.grad is not None else torch.zeros((),device=dev) for p in P]).norm(); c=(1./(g+1e-6)).clamp(max=1.); gn=float(g)
                if math.isfinite(gn):
                    for p,mm,s,r in zip(P,M,S,rms):
                        if p.grad is None: continue
                        G=p.grad*c; mm.mul_(.9).add_(G,alpha=.1); s.mul_(.98).addcmul_(G,G,value=.02); p.sub_(mm/(1-.9**(st+1))/((s/(1-.98**(st+1))).sqrt()+1e-8)*(lr*r))
                for p in P: p.grad=None
            st+=1; ag.append((float(l),*q.tolist(),gn))
            if st%25==0: print(st,n,f'{time.time()-t0:.0f}s lr {lr:.1e} loss,ce,fix,basefix,gnorm',np.round(np.mean(ag,0),3).tolist(),flush=True); ag=[]
            if st%200==0: print('val',st,val(),flush=True); save(str(st))
            if st>=n: break
    print('val end',val()); save('end')
