import sys,re
def norm(s):
    s=s.lower().translate(str.maketrans({'ي':'ی','ك':'ک','ى':'ی','ئ':'ی','أ':'ا','إ':'ا','ؤ':'و','ة':'ه','ۀ':'ه','آ':'ا'}))
    s=re.sub(r'[\u064b-\u065f\u0670\u0654]','',s)
    for a,b in zip('۰۱۲۳۴۵۶۷۸۹','0123456789'): s=s.replace(a,b)
    s=re.sub(r'[^\w\u200c\s]',' ',s).replace('_',' ')
    s=re.sub(r'\u200c+(ها|های|هایی|هام|هاش|هاشون|هامون|تر|ترین|ام|ای|اش|اند|ان)\b',r'\1',s)
    s=re.sub(r'\b(ن?می)[\u200c\s]+(?=\w)',r'\1',s)
    s=re.sub(r'\s+(ها|های|هایی|هام|هاش|هاشون|هامون|تر|ترین)\b',r'\1',s)
    return s.replace('\u200c',' ').split()
def ed(a,b):
    p=list(range(len(b)+1))
    for i,x in enumerate(a,1):
        q=[i]
        for j,y in enumerate(b,1): q.append(min(p[j]+1,q[-1]+1,p[j-1]+(x!=y)))
        p=q
    return p[-1]
def load(f): return dict(l.rstrip('\n').split('\t',1) for l in open(f) if '\t' in l)
if __name__=='__main__':
    r,h=load(sys.argv[1]),load(sys.argv[2]); e=n=c=m=0; per=[]
    for k,t in r.items():
        a,b=norm(t),norm(h.get(k,'')); x=ed(a,b); e+=x;n+=len(a); A,B=''.join(a),''.join(b)
        c+=ed(A,B); m+=len(A); per.append((x/max(1,len(a)),k))
    print(f'{sys.argv[2].split("/")[-1]:34} WER {100*e/n:5.1f}  CER(no space) {100*c/m:5.1f}  ({n} words)')
