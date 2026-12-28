"""Re-run every op of the GPU forward on the CPU with the same inputs and report ops that disagree."""
import json,numpy as np,torch,tzf,collections
from torch.utils._python_dispatch import TorchDispatchMode
from torch.utils._pytree import tree_map
from zap import *
m=tzf.load('../models/fa.tzf'); z=Zap(m).eval().to('mps'); L=json.load(open('../data/ney/validation/00000.lab.json')); raw=np.memmap('../data/ney/validation/00000.i16','<i2','r'); l=L[20]
f=fbank(torch.tensor(raw[l['o']:l['o']+l['n']].astype('f4')/32768)); bad=collections.OrderedDict(); n=[0]
class Cmp(TorchDispatchMode):
    def __torch_dispatch__(s,fn,types,args=(),kw=None):
        kw=kw or {}; c=lambda a:a.detach().cpu() if isinstance(a,torch.Tensor) else a
        name=str(fn)
        skip=any(k in name for k in('view','empty','detach','_to_copy','copy_','expand','transpose','permute','split','slice','select','alias','item','arange','t.default','ones','zeros'))
        ca=None if skip else tree_map(c,args); ck=None if skip else tree_map(c,{k:v for k,v in kw.items() if k!='device'})
        o=fn(*args,**kw)
        if not skip:
            n[0]+=1
            try:
                r=fn(*ca,**ck)
                if isinstance(o,torch.Tensor) and o.is_floating_point():
                    d=float((o.detach().cpu()-r).abs().max())/(float(r.abs().max())+1e-9)
                    if d>1e-3: bad.setdefault(name,[]).append((n[0],round(d,4),[(tuple(a.shape),a.is_contiguous()) if isinstance(a,torch.Tensor) else a for a in args]))
            except Exception as e: bad.setdefault(name+' ERR '+str(e)[:80],[]).append(n[0])
        return o
with torch.no_grad(),Cmp(): z.encode(f[None].to('mps'),torch.tensor([len(f)]).to('mps'))
print(torch.__version__,'ops',n[0])
for k,v in bad.items(): print(k,len(v),v[:3])
