import json,re,time,urllib.request,urllib.parse,glob,os,sys,numpy as np,soundfile as sf,sherpa_onnx as so
os.chdir('../nz')
UA={'User-Agent':'speech-test/1.0'}
def text(**k):
    c='../teara/'+k.pop('n')+'.txt'
    if not os.path.exists(c):
        d=json.load(urllib.request.urlopen(urllib.request.Request("https://en.wikipedia.org/w/api.php?"+urllib.parse.urlencode(dict(format='json',**k)),headers=UA),timeout=60)); open(c,'w').write(d['parse']['text']['*'])
    h=open(c).read(); h=re.sub(r'(?s)<(style|script|sup|table)[^>]*>.*?</\1>',' ',h); h=re.sub(r'<[^>]+>','',h); import html; return html.unescape(h)
import inspect
def rev(t,when):
    u="https://en.wikipedia.org/w/api.php?"+urllib.parse.urlencode(dict(format='json',action='query',prop='revisions',titles=t,rvlimit=1,rvstart=when,rvprop='ids')); d=json.load(urllib.request.urlopen(urllib.request.Request(u,headers=UA),timeout=60)); return next(iter(d['query']['pages'].values()))['revisions'][0]['revid']
norm=lambda t:re.sub(r"[^a-z0-9' ]",' ',t.lower().replace('-',' ').replace('’',"'")).split()
cav=norm(text(n='cav',action='parse',oldid=1001878799,prop='text')); time.sleep(2)
mcg=norm(text(n='mcg',action='parse',oldid=rev('McGillicuddy Serious Party','2006-02-21T06:00:00Z') if not os.path.exists('../teara/mcg.txt') else 0,prop='text'))
def load(f,frm,sec):
    a,sr=sf.read('../teara/'+f,start=0,dtype='float32'); a=a if a.ndim==1 else a.mean(1); a=a[int(frm*sr):int((frm+sec)*sr)]
    k=np.hanning(65)*np.sinc(np.arange(-32,33)*16000/sr); a=np.convolve(a,k/k.sum(),'same'); return np.interp(np.arange(0,len(a)-1,sr/16000),np.arange(len(a)),a).astype('float32')
def cut(a):
    e=np.sqrt((a[:len(a)//320*320].reshape(-1,320)**2).mean(1)); q=e<np.percentile(e,60)*.25; out=[];s=0;run=0
    for i,x in enumerate(q):
        run=run+1 if x else 0
        if run==14 and i-s>75: out.append(a[max(0,s-8)*320:(i-4)*320]); s=i
    return [c/max(np.abs(c).max(),.01)*.6 for c in out if 1.5<len(c)/16000<20]
C=[('Dunedin man',c,cav) for c in cut(load('spoken.ogg',60,300))]+[('Party reader',c,mcg) for c in cut(load('mcgillicuddy.ogg',60,300))]
def infix(h,r):
    "fewest changes from what was heard to any stretch of the article"
    r=np.array(r); d=np.zeros(len(r)+1,int); idx=np.arange(len(r)+1)
    for w in h:
        n=np.empty_like(d); n[0]=d[0]+1; n[1:]=np.minimum(d[:-1]+(r!=w),d[1:]+1); n=np.minimum.accumulate(n-idx)+idx; d=n
    return d.min()
def report(name,f):
    e={};t0=time.time()
    H=[norm(f(c)) for _,c,_ in C]; dt=time.time()-t0
    for h,(s,c,r) in zip(H,C): x=e.setdefault(s,[0,0]); x[0]+=infix(h,r); x[1]+=len(h)
    print(f"{name:26s} "+'  '.join(f"{s}: {100*a/max(1,b):.1f}% of {b} words" for s,(a,b) in e.items())+f"   x{sum(len(c) for _,c,_ in C)/16000/dt:.0f}",flush=True); return H
src=open('bench.py').read(); src=src[src.index('def off(rec)'):]
print(len(C),'pieces'); exec(src)
