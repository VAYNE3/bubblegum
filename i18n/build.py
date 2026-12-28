import json,re,glob,os
R='handy/src/i18n/locales/'
def get(d,k):
    for p in k.split('.'):
        if not isinstance(d,dict) or p not in d: return None
        d=d[p]
    return d
def put(d,k,v):
    *a,l=k.split('.')
    for p in a: d=d.setdefault(p,{})
    d[l]=v
def leaves(x,p=''):
    for k,v in x.items():
        if isinstance(v,dict): yield from leaves(v,p+k+'.')
        else: yield p+k,v
if not os.path.exists('i18n/en.orig.json'):
    for f in glob.glob(R+'*/translation.json'): open('i18n/'+f.split('/')[-2]+'.orig.json','w').write(open(f).read())
OV={'onboarding.try.giveFive':'You got it! Now pop me','onboarding.try.highFive':'Pop the bubble','onboarding.try.doneHold':"Pop! That's holding.",'onboarding.done.highFiveLabel':'Pop the bubble',
 'sidebar.postProcessing':'Smart Edit','settings.debug.postProcessingToggle.label':'Smart Edit','settings.general.shortcut.title':'Shortcuts',
 'settings.general.shortcut.bindings.transcribe_with_post_process.name':'Smart Edit Shortcut','settings.general.shortcut.bindings.transcribe_with_post_process.description':'Works like the main shortcut, then tidies your words with AI before typing them.',
 'errors.postProcessFailedTitle':'Pasted Without Smart Edit','errors.postProcessFailed':"Smart Edit didn't finish, so your words were pasted as you said them.",'errors.filePostProcessFailedTitle':'Transcribed Without Smart Edit','errors.filePostProcessFailed':"Smart Edit didn't finish, so the transcript was saved as is.",
 'settings.about.sourceCode.title':'Built on Handy','settings.about.sourceCode.description':'Bubblegum is a redesigned version of the open-source app Handy. See the original code','settings.about.supportDevelopment.title':'Support Handy','settings.about.supportDevelopment.description':'Help the people who make Handy, the app Bubblegum is built on',
 'settings.about.acknowledgments.ggml.details':'English and the other models run on transcribe.cpp and ggml. Thanks to the amazing work by Georgi Gerganov and contributors.','modelSelector.streaming':'Live','settings.postProcessing.hotkey.title':'Smart Edit','settings.postProcessing.api.title':'AI provider','settings.postProcessing.prompts.title':'Instructions'}
FAOV={'onboarding.try.giveFive':'گرفتی! حالا بترکونم','onboarding.try.highFive':'ترکاندن حباب','onboarding.try.doneHold':'ترکید! این حالت نگه‌داشتن بود.','onboarding.done.highFiveLabel':'ترکاندن حباب'}
en=json.load(open('i18n/en.orig.json'))
KEEP={'settings.debug.updateChecks.lockedDescription'}
def brand(v): return re.sub(r'\bHandy(?=\b|[^\x00-\x7f])','Bubblegum',v)
for k,v in list(leaves(en)):
    if isinstance(v,str): put(en,k,brand(v) if k not in KEEP else v)
for k,v in OV.items(): assert get(en,k) is not None,k; put(en,k,v)
new=[l.rstrip('\n').split('|') for l in open('i18n/new.txt')]
for k,e,f in new: put(en,k,e)
fa={}
T={}
for f in ('i18n/fa1.txt','i18n/fa2.txt'):
    for l in open(f):
        l=l.rstrip('\n')
        if l: k,v=l.split('=',1); T[k]=v
T.update(FAOV); T.update({k:f for k,_,f in new})
miss=[];tok=lambda s:sorted(re.findall(r'{{\w+}}|</?\w+/?>|\$\{output\}',s))
for k,v in leaves(en):
    if k not in T: miss.append(k); put(fa,k,v); continue
    if tok(v)!=tok(T[k]): print('PLACEHOLDER',k,tok(v),tok(T[k]))
    put(fa,k,T[k])
print('missing fa:',miss); print('extra fa:',[k for k in T if get(en,k) is None])
def dump(l,d): os.makedirs(R+l,exist_ok=True); open(R+l+'/translation.json','w').write(json.dumps(d,ensure_ascii=False,indent=2)+'\n')
dump('en',en)  # the app itself is English only
SAME=set(k for k,_,_ in new)|{'onboarding.try.giveFive','onboarding.try.highFive','onboarding.done.highFiveLabel','onboarding.try.doneHold','settings.about.sourceCode.title','settings.about.sourceCode.description','settings.about.supportDevelopment.title','settings.about.supportDevelopment.description'}
for f in glob.glob('i18n/*.orig.json'):
    l=os.path.basename(f)[:-10]
    if l=='en': continue
    d=json.load(open(f))
    for k,v in list(leaves(d)):
        if isinstance(v,str): put(d,k,brand(v))
    for k in sorted(SAME):
        if get(en,k) is not None: put(d,k,get(en,k))
    dump(l,d)
