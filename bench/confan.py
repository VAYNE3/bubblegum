import os
T=os.environ['TMPDIR']; D={s:[[tuple(map(float,c.split(','))) for c in l.rstrip('\n').split('\t')[1:]] for l in open(f'{T}/c.{s}')] for s in ('en','cs','sp','ra')}
for j,t in enumerate((1.2,2.0,3.2,5.0,10)):
    for name,fn in (('en-fa(en) - fa(fa)',lambda r:r[1][0]-r[0][0]),('en-fa(en) - en-fa(fa)',lambda r:r[1][0]-r[2][0]),('min of both',lambda r:min(r[1][0]-r[0][0],r[1][0]-r[2][0])),('sum',lambda r:(2*r[1][0]-r[0][0]-r[2][0])/2)):
        v={s:sorted(fn(r[3*j:3*j+3]) for r in R if max(x[1] for x in r[3*j:3*j+3])>=3) for s,R in D.items()}; fa=sorted(v['cs']+v['sp']+v['ra']); en=v['en']
        best=min(((sum(x<=c for x in en)/len(en)+sum(x>c for x in fa)/len(fa)),c) for c in [i/50-1 for i in range(101)]); c=best[1]
        print(t,f'{name:22} thr {c:+.2f} en missed {sum(x<=c for x in en)/len(en):.3f} fa missed {sum(x>c for x in fa)/len(fa):.3f} | cs {sum(x>c for x in v["cs"])}/{len(v["cs"])} sp {sum(x>c for x in v["sp"])}/{len(v["sp"])} ra {sum(x>c for x in v["ra"])}/{len(v["ra"])} | en q05 {en[int(.05*len(en))]:+.2f} fa q95 {fa[int(.95*len(fa))]:+.2f}')
