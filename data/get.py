import json,sys,urllib.request,os,concurrent.futures as cf,time
out=os.path.dirname(os.path.abspath(__file__))
jobs=[('shenasa/persian-colloquial-spontaneous-test','spontaneous/','spont'),('shenasa/persian-colloquial-read-speech','read/','read'),('shenasa/persian-radio-verified-asr','','radio'),('Perle-ai/ASR_Code_Switch','persian','cs')]
L=[]
for repo,pre,name in jobs:
    d=json.load(urllib.request.urlopen(f'https://huggingface.co/api/datasets/{repo}'))
    for s in d['siblings']:
        f=s['rfilename']
        if pre in f or f.endswith(('.csv','.tsv','.json','.jsonl','README.md')):
            L.append((f'https://huggingface.co/datasets/{repo}/resolve/main/{f}',os.path.join(out,name,f)))
def g(t):
    u,p=t
    if '..' in p.split('/') or os.path.exists(p): return 0
    os.makedirs(os.path.dirname(p),exist_ok=True)
    for i in range(4):
        try:
            b=urllib.request.urlopen(u,timeout=60).read(); open(p,'wb').write(b); return 0
        except Exception as e: err=e; time.sleep(1+i)
    print(u,err); return 1
with cf.ThreadPoolExecutor(16) as ex: print(len(L),'failed',sum(ex.map(g,L)))
