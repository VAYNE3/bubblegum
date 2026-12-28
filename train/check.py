import tzf,torch,numpy as np,sys,time
from zap import *
m=tzf.load('../models/fa.tzf'); tzf.save(m,'/tmp/claude-501/rt.tzf'); print('roundtrip exact',open('../models/fa.tzf','rb').read()==open('/tmp/claude-501/rt.tzf','rb').read())
z=Zap(m).eval(); print(m['pieces'][:20],len(m['pieces']))
R=dict(l.rstrip('\n').split('\t') for l in open('../data/radio.ref'))
for l in open('../data/radio.list').read().split('\n')[1:9]:
    i,p=l.split('\t'); x=torch.tensor(np.fromfile(p,'<f4')); f=fbank(x)
    with torch.no_grad(): e,n=z.encode(f[None],torch.tensor([len(f)]))
    print(i,'|',R[i]); print('   ',''.join(z.pieces[t] for t,_ in z.greedy(e,n)[0]).replace('▁',' '))
