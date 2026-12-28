"""Drive the app's speech worker over its real protocol. worker.py BIN MODEL MODE(live|run) SPEED LANG WAV.f32... ; prints text, latency, CPU"""
import sys,struct,json,subprocess,time,resource,array,os,threading
bin_,model,mode,speed,lang=sys.argv[1:6]; files=sys.argv[6:]
p=subprocess.Popen([bin_,'--transcribe-worker'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=open(os.environ.get('ERR','/dev/null'),'w'))
def send(m,pcm=b''):
    j=json.dumps(m).encode(); p.stdin.write(struct.pack('<I',len(j))+j+struct.pack('<I',len(pcm))+pcm); p.stdin.flush()
def recv():
    n,=struct.unpack('<I',p.stdout.read(4)); j=json.loads(p.stdout.read(n)); k,=struct.unpack('<I',p.stdout.read(4)); p.stdout.read(k); return j
def ask(m,pcm=b''): send(m,pcm); return recv()
R=dict(task='Transcribe',timestamps='Auto',pnc='Default',itn='Default',diarize='Default',transcript_style='Default',language=None if lang=='auto' else lang,target_language=None,keep_special_tags=False,spec_k_drafts=0,family=None,vocabulary=[w for w in os.environ.get('WORDS','').split(',') if w],prompt=None,prefix=None)
S=dict(commit_policy='Auto',stable_prefix_agreement_n=0,family=None)
t=time.time(); h=ask({'Hello':{'list_devices':False}}); print('hello',round(time.time()-t,2),str(h)[:80]); t=time.time()
l=ask({'Load':{'path':model,'backend':os.environ.get('BACKEND','Auto'),'device':'Auto'}}); print('load',round(time.time()-t,2),str(l)[:300])
def cpu():
    o=subprocess.run(['ps','-o','cputime=,rss=','-p',str(p.pid)],capture_output=True,text=True).stdout.split()
    if not o: return 0,0
    m,s=o[0].rsplit(':',1); return int(m.split(':')[-1])*60+float(s),int(o[1])/1024
for f in files:
    x=open(f,'rb').read(); dur=len(x)/64000; c0=cpu(); t0=time.time()
    if mode=='run': r=ask({'Run':{'options':R}},x); print(f'\n{os.path.basename(f)} {dur:.1f}s run {time.time()-t0:.2f}s',(r.get('Transcript') or r).get('language'),'|',(r.get('Transcript') or {'text':r})['text'])
    else:
        r=ask({'StreamBegin':{'run':R,'stream':S}}); step=1920; last=''; ch=0; worst=0; first=None; q=[]
        for i in range(0,len(x),step*4):
            target=t0+i/64000/float(speed); d=target-time.time()
            if float(speed)<100 and d>0: time.sleep(d)
            a=time.time(); r=ask('Feed',x[i:i+step*4]); worst=max(worst,time.time()-a)
            if 'Fed' not in r: print(r); break
            tx=r['Fed']['text']
            if tx:
                if first is None and tx['full'].strip(): first=i/64000
                full=tx['full']; k=os.path.commonprefix([full,last]); ch+=len(last)-len(k); last=full
                if os.environ.get('TRACE'): print(f'  {i/64000:5.1f}s [{tx["committed"]}]{tx["tentative"]}')
        a=time.time(); r=ask({'Finalize':{'want_language':True}}); c1=cpu(); F=r.get('Finalized') or {}
        print(f'\n{os.path.basename(f)} {dur:.1f}s live, first text at {first}s, slowest feed {worst*1000:.0f}ms, final {1000*(time.time()-a):.0f}ms, CPU {100*(c1[0]-c0[0])/max(.01,time.time()-t0):.0f}%, {c1[1]:.0f}MB',F.get('language'),'|',(F.get('text') or {'full':r})['full'])
p.stdin.close(); p.wait(5)
