import json,time,numpy as np,torch,tzf
from zap import *
m=tzf.load('../models/fa.tzf'); z=Zap(m).to('mps'); raw=np.memmap('../data/ney/validation/00000.i16','<i2','r')
L=sorted(json.load(open('../data/ney/validation/00000.lab.json')),key=lambda l:l['n'])[200:216]; t=time.time(); F_=[fbank(torch.tensor(raw[l['o']:l['o']+l['n']].astype('f4')/32768)) for l in L]; print('fbank',time.time()-t)
n=torch.tensor([len(x) for x in F_]); X=torch.stack([torch.cat([x,x[-1:].expand(int(n.max())-len(x),-1)]) for x in F_]).to('mps'); n=n.to('mps'); sec=float(n.sum())/100
for dt in (None,torch.float16):
  for ck in (False,True):
    z.train(); z.ckpt=ck
    for i in range(4):
        torch.mps.synchronize(); t=time.time()
        with torch.autocast('mps',dtype=dt,enabled=dt is not None): e,_=z.encode(X,n,chunk=16)
        l=e.float().pow(2).mean(); l.backward(); torch.mps.synchronize(); d=time.time()-t
        if i==0: g=z.P['encoder/encoders/2/proj/weight'].w.grad
    print(dt,'ckpt',ck,f'{sec:.0f}s audio in {d:.2f}s = {sec/d:.0f}x','mem',round(torch.mps.driver_allocated_memory()/1e9,2),'loss',float(l))
