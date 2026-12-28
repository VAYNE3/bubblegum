"""Neyshekar parquet -> f32 clips + tokenised text. Splits stay speaker-disjoint."""
import pyarrow.parquet as pq, numpy as np, io, wave, re, glob, os, sys, json
D=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../data')
def clean(t):
    t=t.translate(str.maketrans({'ي':'ی','ك':'ک','ى':'ی','ة':'ه','٪':'%'})); t=re.sub(r'[\u064b-\u0652\u0670]','',t).replace('\u200f','').replace('\u200e','')
    t=re.sub(r'\u200c+','\u200c',t); t=re.sub(r' *\u200c *','\u200c',t); return ' '.join(t.split())
def wav(b):
    with wave.open(io.BytesIO(b)) as w: assert w.getframerate()==16000 and w.getnchannels()==1 and w.getsampwidth()==2; return np.frombuffer(w.readframes(w.getnframes()),'<i2')
def rows(f):
    for b in pq.ParquetFile(f).iter_batches(256):
        for r in b.to_pylist(): yield r
def main(split,n=None):
    out=f'{D}/ney/{split}'; os.makedirs(out,exist_ok=True); meta=[]; 
    for f in sorted(glob.glob(f'{D}/ney/{split}-*.parquet')):
        tag=f.split('-')[1]; dst=f'{out}/{tag}.i16'
        if os.path.exists(f'{out}/{tag}.json'): continue
        M=[]; o=0
        with open(dst,'wb') as w:
            for r in rows(f):
                try: x=wav(r['audio']['bytes'])
                except Exception as e: continue
                w.write(x.tobytes()); M.append(dict(id=str(r['id']),o=o,n=len(x),t=clean(r['text']),s=str(r['speaker_id']))); o+=len(x)
        json.dump(M,open(f'{out}/{tag}.json','w'),ensure_ascii=False); print(split,tag,len(M),o/16000/3600,'h',len({m['s'] for m in M}),'spk')
if __name__=='__main__': [main(s) for s in sys.argv[1:]]
