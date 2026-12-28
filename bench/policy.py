import os,random
T=os.environ['TMPDIR']; D=[]
for s in ('en','cs','sp','ra'):
    for l in open(f'{T}/c.{s}'):
        c=[tuple(map(float,x.split(','))) for x in l.rstrip('\n').split('\t')[1:]]
        D.append((s,[(c[3*j+1],c[3*j+2]) for j in range(5)]))
def run(pol,data):
    miss={};when=[]
    for s,r in data:
        out=None
        for j,(hi,lo) in enumerate(pol):
            (e,ne),(f,nf)=r[j]
            if max(ne,nf)<3 and j<3: continue
            m=e-f
            if m>hi: out='en'
            elif m<lo: out='fa'
            if out: when.append((1.2,2,3.2,5)[j]);break
        out=out or 'fa'
        k=miss.setdefault(s,[0,0]);k[1]+=1;k[0]+=(out=='en')!=(s=='en')
    return miss,sum(when)/len(when)
P={'one shot at 2.0':[(9,-99),(.12,.12)]+[(-.1,-.1)]*2,
 'A':[(.4,-99),(.2,-.15),(.05,-.15),(-.1,-.1)],
 'B':[(.4,-.6),(.2,-.1),(.05,-.12),(-.1,-.1)],
 'C':[(.4,-.35),(.15,0.0),(.0,-.1),(-.1,-.1)]}
for n,p in P.items():
    print(n,*run(p,D))
    random.seed(1)
    for h in (0,1): print('   half',h,run(p,[d for i,d in enumerate(D) if i%2==h])[0])
