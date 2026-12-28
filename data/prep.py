import csv,json,os,subprocess,concurrent.futures as cf
D=os.path.dirname(os.path.abspath(__file__)); S={}
r=lambda p:list(csv.DictReader(open(os.path.join(D,p),encoding='utf-8-sig')))
S['spont']=[(x['recording_id'],'spont/spontaneous/'+x['file_name'],x['text']) for x in r('spont/spontaneous/metadata.csv')]
S['read']=[(x['file_name'].split('/')[-1][:-4],'read/read/'+x['file_name'],x['verified_text']) for x in r('read/read/metadata.csv') if x['unseen_prompt_test']=='True']
S['radio']=[(x['file_name'][6:-4],'radio/test300/'+x['file_name'],x['gold']) for x in r('radio/test300/metadata.csv')]
cs=[json.loads(l) for l in open(D+'/cs/data/persian_english/metadata.jsonl')]
print({k:str(v)[:150] for k,v in cs[0].items()})
tk=[k for k in cs[0] if k in('transcription','text','transcript','sentence','reference','ground_truth')][0]
S['cs']=[(x['file_name'].split('/')[-1][:-4],'cs/data/persian_english/'+x['file_name'],x[tk]) for x in cs]
os.makedirs(D+'/f32',exist_ok=True); jobs=[]
for n,L in S.items():
    with open(f'{D}/{n}.list','w') as l, open(f'{D}/{n}.ref','w') as f:
        for i,p,t in L:
            o=f'{D}/f32/{n}_{i}.f32'; l.write(f'{i}\t{o}\n'); f.write(i+'\t'+' '.join(t.split())+'\n'); jobs.append((f'{D}/{p}',o))
def c(j): return subprocess.run(['ffmpeg','-nostdin','-y','-v','error','-i',j[0],'-ac','1','-ar','16000','-f','f32le',j[1]]).returncode
with cf.ThreadPoolExecutor(8) as e: print({k:len(v) for k,v in S.items()},'errors',sum(e.map(c,jobs)))
