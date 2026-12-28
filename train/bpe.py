import re
class BPE:
    """SentencePiece-BPE style encoder: merge the adjacent pair whose joined piece has the lowest id."""
    def __init__(s,pieces): s.id={}; [s.id.setdefault(p,i) for i,p in enumerate(pieces) if i>2 and i!=12]; s.p=pieces; s.c={}
    def word(s,w):
        if w in s.c: return s.c[w]
        t=list('▁'+w)
        while True:
            b=min(((s.id.get(t[i]+t[i+1],1<<30),i) for i in range(len(t)-1)),default=(1<<30,0))
            if b[0]==1<<30: break
            t[b[1]:b[1]+2]=[t[b[1]]+t[b[1]+1]]
        s.c[w]=r=[s.id.get(x,2) for x in t]; return r
    def __call__(s,text): return [i for w in text.split() for i in s.word(w)]
