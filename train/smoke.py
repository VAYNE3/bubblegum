import sys,time; sys.argv=['x','x','1','1e-3']; src=open('train.py').read(); i=src.index("if __name__"); exec(src[:i]); dev='mps'; m=tzf.load(BASE); T=Zap(m).eval().to(dev); z=Zap(m).to(dev)
V=batches(items('validation')); print(len(V),'batches')
for k in range(12):
    t=time.time(); l,q=loss(z,V[k],True,16 if k%2 else 0); l.backward(); torch.mps.synchronize(); print(k,len(V[k]),round(sum(x['n'] for x in V[k])/16000),'s',round(time.time()-t,2),float(l),q.tolist(),round(torch.mps.driver_allocated_memory()/1e9,1))
