"""Merge references into the base model's own transcripts: keep its style, fix only its wrong words."""
import sys,json,glob,os,re,difflib
sys.path.insert(0,os.path.join(os.path.dirname(os.path.abspath(__file__)),'../data'))
from score import norm
key=lambda w:''.join(norm(w))
END='.,؟!،؛:?…»"'
def merge(hyp,ref):
    h=hyp.split(); r=[w for w in ref.split() if key(w)]; a=[key(w) for w in h]; b=[key(w) for w in r]; out=[]; fixes=0
    for op,i,j,k,l in difflib.SequenceMatcher(None,a,b,False).get_opcodes():
        H,R=h[i:j],r[k:l]; sh,sr=''.join(a[i:j]),''.join(b[k:l])
        if op=='equal' or sh==sr or re.search(r'\d',sh+sr): out+=H; continue
        fixes+=1; R=[w.strip(END+'«(') if n+1<len(R) or j<len(h) else w for n,w in enumerate(R)]
        if R and H:
            m=re.search('['+re.escape(END)+']+$',H[-1]); R[-1]=R[-1].rstrip(END)+(m.group().replace('"','') if m else '')
        out+=R
    return ' '.join(x for x in out if x),fixes,len(b)
if __name__=='__main__':
    split=sys.argv[1]; D=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../data/ney',split); tot=fx=wd=bad=0
    for f in sorted(glob.glob(D+'/*.json')):
        if f.endswith('.lab.json'): continue
        M=json.load(open(f)); H=dict(l.rstrip('\n').split('\t',1) for l in open(f[:-5]+'.hyp') if '\t' in l); L=[]
        for m in M:
            h=H.get(m['id'],''); t,x,n=merge(h,m['t']); tot+=1; fx+=x; wd+=n
            if x>max(2,.4*n) or not h: bad+=1; continue     # wrong transcript or unusable clip
            L.append(dict(m,t=t,x=x))
        json.dump(L,open(f[:-5]+'.lab.json','w'),ensure_ascii=False); print(f[-20:],len(L),'with fixes',sum(l['x']>0 for l in L))
    print('clips',tot,'dropped',bad,'fix spans/word',fx/max(1,wd))
