"""Best TDT path of the corrected text under the base model -> per-clip decision points (frame, prev tokens, token, duration)."""
import sys,json,glob,os,time,numpy as np,torch,tzf,bpe
from zap import *
D=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../data/ney'); NEG=-1e30
def viterbi(lb,ly,ld):
    """lb,(U+1,T) blank; ly (U,T) next token; ld (U+1,T,5) durations -> [(t,u,tok?1:0,d)], score"""
    U,T=lb.shape[0]-1,lb.shape[1]; A=np.full((U+1,T+1),NEG); bp=np.zeros((U+1,T+1),'i1')-1; A[0,0]=0
    for u in range(U+1):
        if u:   # token u-1 -> u from any t with duration d (end clamps to T)
            for d in range(5):
                s=A[u-1,:T]+ly[u-1]+ld[u-1,:,d]
                if d==0: tgt=slice(0,T); v=s
                else:
                    v=np.full(T+1,NEG); m=T-d
                    if m>0: v[d:T]=s[:m]
                    q=max(0,T-d); k=q+int(np.argmax(s[q:])); v[T]=s[k]; tgt=slice(0,T+1)
                    if s[k]>A[u,T]: tailk=k
                better=v>A[u,tgt]; A[u,tgt]=np.where(better,v,A[u,tgt]); bp[u,tgt]=np.where(better,d,bp[u,tgt])
        a=A[u]; b=lb[u]; l=ld[u]; back=bp[u]
        for t in range(1,T+1):  # blanks, in time order
            for d in range(1,5):
                p=t-d
                if p<0: break
                s=a[p]+b[p]+l[p,d]
                if s>a[t]: a[t]=s; back[t]=10+d
            if t==T:
                for p in range(max(0,T-4),T):
                    for d in range(T-p,5):
                        s=a[p]+b[p]+l[p,d]
                        if s>a[T]: a[T]=s; back[T]=10+d; endp=p
    # trace
    P=[]; u,t=U,T; sc=A[U,T]
    if sc<=NEG/2: return None,sc
    while u or t:
        k=int(back_at(bp,A,lb,ly,ld,u,t,T)[0]); p=back_at(bp,A,lb,ly,ld,u,t,T)[1]
        if k>=10: P.append((p,u,0,k-10)); t=p
        else: P.append((p,u-1,1,k)); u-=1; t=p
    return P[::-1],sc
def back_at(bp,A,lb,ly,ld,u,t,T):
    k=int(bp[u,t])
    if t<T: return k,(t-(k-10) if k>=10 else t-k)
    best=(NEG,0,0)                      # end state: durations may overshoot T
    for p in range(max(0,T-4),T):
        for d in range(max(1,T-p),5):
            s=A[u,p]+lb[u,p]+ld[u,p,d]
            if s>best[0]: best=(s,10+d,p)
            if u:
                s=A[u-1,p]+ly[u-1,p]+ld[u-1,p,d]
                if s>best[0]: best=(s,d,p)
    return best[1],best[2]
if __name__=='__main__':
    dev='mps' if torch.backends.mps.is_available() else 'cpu'; m=tzf.load(sys.argv[2]); z=Zap(m).eval().to(dev); zc=Zap(m).eval(); torch.set_num_threads(3); B=bpe.BPE(m['pieces']); CH=int(sys.argv[3]) if len(sys.argv)>3 else 0; t0=time.time()
    from concurrent.futures import ProcessPoolExecutor
    with ProcessPoolExecutor(3) as ex, torch.no_grad():
        for f in sorted(glob.glob(f'{D}/{sys.argv[1]}/*.lab.json')):
            o=f.replace('.lab.json',f'.ali{CH or str()}.json')
            if os.path.exists(o): continue
            L=json.load(open(f)); raw=np.memmap(f.replace('.lab.json','.i16'),'<i2','r'); L=[l for l in L if 8000<l['n']<16000*18]; L=[l for i,l in enumerate(L) if l['x'] or sys.argv[1]!='train' or i%4==0]; L.sort(key=lambda l:l['n']); out=[]; fut=[]; i=0; h=0
            while i<len(L):
                bs=max(1,min(24,int(16000*90/L[min(len(L)-1,i+8)]['n']))); b=L[i:i+bs]; i+=bs
                F=[fbank(torch.tensor(raw[l['o']:l['o']+l['n']].astype('f4')/32768)) for l in b]; n=torch.tensor([len(x) for x in F]); W=-(-int(n.max())//96)*96+8; X=torch.stack([torch.cat([x,x[-1:].expand(W-len(x),-1)]) for x in F]).to(dev)
                e,en=z.encode(X,n.to(dev),chunk=CH); ep=zc.lin(e.cpu(),'joiner.encoder_proj'); en=en.tolist(); h+=int(n.sum())/360000
                for k,l in enumerate(b):
                    y=B(l['t'])
                    if 2 in y or not y or len(y)>4*en[k]: continue
                    y=[0]*6+y; ctx=torch.tensor([y[j:j+6] for j in range(len(y)-5)],device='cpu'); lt,ld=zc.joint(ep[k,:en[k]][None],zc.predict(ctx)[:,None]); lt=lt.log_softmax(-1); ld=ld.log_softmax(-1); nx=torch.tensor(y[6:])
                    fut.append((l,y[6:],ex.submit(viterbi,lt[...,0].cpu().numpy().astype('f8'),lt[:-1].gather(-1,nx[:,None,None].expand(-1,en[k],1))[...,0].cpu().numpy().astype('f8'),ld.cpu().numpy().astype('f8'))))
                if len(fut)%200<bs: print(f'{os.path.basename(f)} {i}/{len(L)} {h:.2f}h {time.time()-t0:.0f}s',flush=True)
            for l,y,r in fut:
                p,s=r.result()
                if p: out.append(dict(id=l['id'],o=l['o'],n=l['n'],x=l['x'],y=y,p=p,s=s/len(y)))
            json.dump(out,open(o,'w')); print(o[-22:],len(out),'score/token',np.mean([a['s'] for a in out]),flush=True)
