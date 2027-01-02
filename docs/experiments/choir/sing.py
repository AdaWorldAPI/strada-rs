"""A choir out of nothing but crates/strada/src/mouths.rs: a witness, not the instrument.

    python sing.py 7        # choir_7.wav, and choir_7.msg for a face that moves its lips

Twelve singers, sums of partials, each on its exact pitch. The first one leads; the mouth is hers.
"""
import json,re,struct,sys,wave
from pathlib import Path
import numpy as np
R=24000
SRC=(Path(__file__).parents[3]/'crates/strada/src/mouths.rs').read_text()
part=lambda name: [float(x) for x in re.findall(r'-?\d+\.?\d*', re.sub(r'//[^\n]*', '', SRC.split(f'pub const {name}:')[1].split('= ',1)[1].split('];\n')[0]))]
NAMES=['a','e','i','o','u','oe','ue','schwa','m','n','l']
P=np.array(part('AT')); T=np.array(part('MOUTHS')).reshape(9,11,21)
LIPS=dict(zip(NAMES,np.array(part('LIPS')).reshape(11,3)))
V={k:{n:dict(db=T[i,j]) for j,n in enumerate(NAMES)} for i,k in enumerate(['s1','s2','a1','a2','t1','t2','b1','b2','b3'])}
SYL={'ah':('', 'a'),'la':('l','a'),'no':('n','o'),'mi':('m','i'),'lu':('l','u'),'me':('m','e'),'loe':('l','oe'),'men':('m','e','n'),'oo':('','u')}
def compose(seed,bars=8,bpm=72):
    g=np.random.default_rng(seed); key=int(g.integers(55,60)); beat=60/bpm
    scale=[0,2,4,5,7,9,11]; deg=lambda d:key+12*(d//7)+scale[d%7]
    go={0:[3,5,4,1],1:[4,6],2:[5,3],3:[4,0,1],4:[0,5],5:[3,1],6:[0]}
    ch=[0]
    while len(ch)<bars-2: ch.append(int(g.choice(go[ch[-1]])))
    ch+=[4,0] if ch[-1]!=4 else [3,0]
    rng={'s':(60,79),'a':(55,70),'t':(48,65),'b':(40,57)}; last=dict(s=key+12,a=key+7,t=key,b=key-12); out={v:[] for v in rng}
    words=[str(g.choice(['la','no','mi','lu','ah','me','loe'])) for _ in range(bars*4)]
    for b,c in enumerate(ch):
        pcs=[(deg(c+k))%12 for k in (0,2,4)]; end=b==bars-1
        root=min((n for n in range(*rng['b']) if n%12==pcs[0]),key=lambda n:(abs(n-last['b']),n)); last['b']=root
        used=[pcs[0]]
        for v in 'ta':
            c2=[n for n in range(*rng[v]) if n%12 in pcs and n>root+3 and (v=='t' or n>last['t'])]
            last[v]=min(c2,key=lambda n:abs(n-last[v])+(3 if n%12 in used else 0)+g.random()); used.append(last[v]%12)
        t=b*4*beat
        for v in 'bta': out[v].append((t,4*beat*(1.6 if end else 1),last[v],'men' if end else words[b*4]))
        # the first voice is free over that
        if end: out['s'].append((t,6.4*beat,min((n for n in range(*rng['s']) if n%12 in pcs and n>last['a']),key=lambda n:abs(n-last['s'])),'men')); continue
        rh=[[2,1,1],[1,1,2],[1.5,.5,2],[3,1],[1,.5,.5,2]][int(g.integers(5))]; x=0
        for i,d in enumerate(rh):
            on=x%2==0; lo=max(rng['s'][0],last['a']+1); pool=[n for n in range(lo,rng['s'][1]) if (n%12 in pcs if on else (n-key)%12 in scale)]
            n=min(pool,key=lambda n:abs(n-last['s']-g.choice([-3,-2,2,3]))+.5*abs(n-key-12)*.2); last['s']=n
            out['s'].append((t+x*beat,d*beat,n,words[b*4+i])); x+=d
    # the last two are one word
    for v in out: s=out[v][-2]; out[v][-2]=(*s[:3],'ah')
    return out,dict(key=key,bpm=bpm,chords=ch)
def track(notes,total,lead=.0):
    """every 10 ms: pitch in semitones, level, and what share each sound has"""
    n=int(total*100)+1; t=np.arange(n)/100; names=list(LIPS); W=np.zeros((n,len(names))); hz=np.zeros(n); lv=np.zeros(n)
    marks=[]
    for a,d,p,w in notes:
        s=SYL[w]; c=.09 if s[0] else 0
        if c: marks.append((a-c,s[0],.55))
        marks.append((a,s[1],1.0))
        if len(s)>2: marks.append((a+d-.7,s[2],.55))
        marks.append((a+d-.06,None,0.))
    # one ends where the next begins
    marks.sort(key=lambda m:m[0]); marks=[m for i,m in enumerate(marks) if not(m[1] is None and i+1<len(marks) and marks[i+1][0]-m[0]<.2)]
    last='schwa'
    goal=np.zeros(n); cur=np.zeros(len(names)); k=-1
    for i in range(n):
        while k+1<len(marks) and marks[k+1][0]<=t[i]+.03: k+=1
        if k>=0:
            m=marks[k]; last=m[1] or last; goal[i]=m[2]
        e=np.zeros(len(names)); e[names.index(last)]=1; cur+=(e-cur)*(1-np.exp(-.01/.022)); W[i]=cur
    y=0
    for i in range(n): y+=(goal[i]-y)*(1-np.exp(-.01/(.05 if goal[i]>y else .07))); lv[i]=y
    cut=np.array([a for a,*_ in notes]); pi=np.array([q[2] for q in notes],float); z=pi[0]
    for i in range(n):
        g=pi[max(0,np.searchsorted(cut,t[i]+.04)-1)]; z+=(g-z)*(1-np.exp(-.01/.03)); hz[i]=z
    age=t-cut[np.clip(np.searchsorted(cut,t,'right')-1,0,None)]
    return names,W,hz,lv,age
def sing(notes,total,voice,seed,at=0.,bright=5.,ring=9.,off=0.,wait=0.):
    g=np.random.default_rng(seed); names,W,hz,lv,age=track(notes,total); n=len(hz); t10=np.arange(n)/100
    vib=.28*np.clip((age-.25)/.5,0,1)*np.sin(2*np.pi*np.cumsum(5.4+.3*g.standard_normal()+.25*np.sin(t10*.7+g.random()*6))/100+g.random()*6)
    wander=np.convolve(g.standard_normal(n+60),np.hanning(60)/np.hanning(60).sum()**.5/2.2,'valid')[:n]*.07
    N=int(total*R); ts=np.arange(N)/R; f=440*2**((np.interp(ts-wait,t10,hz+vib+wander)+off-69)/12); ph=2*np.pi*np.cumsum(f)/R
    E=np.array([[V[voice][s]['db'][j]-{'m':7,'n':7,'l':4,'i':0,'u':0}.get(s,0) for j in range(len(P))] for s in names]); E=E+bright*np.log2(np.maximum(P,500)/500)+ring*np.exp(-((P-2900)/650)**2)
    env=10**((W@E)/20); H=int(9000/f.min()); y=np.zeros(N); hop=R//100; f10=f[::hop][:n]
    amp=np.zeros((n,))
    for k in range(1,min(H,70)+1):
        fk=f10*k; m=min(len(fk),n); x=np.interp(np.log(fk),np.log(P),np.arange(len(P))); i=np.minimum(x.astype(int),len(P)-2); r=x-i; row=np.arange(m)
        a=env[row,i]**(1-r)*env[row,i+1]**r; a=np.where(fk>8800,0,a); y+=np.interp(ts-wait,t10[:m],a)*np.sin(k*ph+g.random()*6.3)
    y*=np.interp(ts-wait,t10,lv)*(1+.05*np.interp(ts,t10,wander/.07))
    b=g.standard_normal(N); b=np.diff(b,prepend=0); y+=.0035*b*np.interp(ts,t10,lv)
    return y
def mouth(notes,total):
    names,W,_,lv,_=track(notes,total); L=np.array([LIPS[s] for s in names]); X=W@L; X=X*np.clip(lv/.35,0,1)[:,None]; X[:,0]*=.85+.25*np.clip(lv,0,1)
    out=[(0,0,0,0)]
    for i in range(0,len(X),3):
        v=tuple(round(float(q),3) for q in X[i])
        if max(abs(a-b) for a,b in zip(v,out[-1][1:]))>.02: out.append((i*10,*v))
    return out+[(int(total*1000)-20,0,0,0)]
def room(l,seed,sec=2.2):
    g=np.random.default_rng(seed); n=int(sec*R); h=g.standard_normal(n)*np.exp(-6.9*np.arange(n)/n); h=np.convolve(h,np.ones(4)/4,'same'); h[:int(.02*R)]=0; h/=np.sqrt((h**2).sum())
    m=len(l)+n; q=1<<int(np.ceil(np.log2(m))); return np.fft.irfft(np.fft.rfft(l,q)*np.fft.rfft(h,q),q)[:len(l)]
CAST=dict(s=['s1','s2','s1'],a=['a1','a2','a1'],t=['t1','t2','t1'],b=['b1','b2','b3'])
def choir(seed):
    score,info=compose(seed); score={v:[(a+.6,d,p,w) for a,d,p,w in n] for v,n in score.items()}; total=max(a+d for v in score.values() for a,d,*_ in v)+2.0; g=np.random.default_rng(seed+99); L=np.zeros(int(total*R)); Rr=L.copy()
    from concurrent.futures import ProcessPoolExecutor
    jobs=[]
    for v,who in CAST.items():
        for i,w in enumerate(who):
            lead=v=='s' and i==0; jobs.append((v,lead,(score[v],total,w,seed*100+len(jobs),0.,5.,7. if v in 'sa' else 11.,0. if lead else g.normal()*.06,0. if lead else g.random()*.03)))
    with ProcessPoolExecutor(4) as ex: ys=list(ex.map(sing,*zip(*[j[2] for j in jobs])))
    lead=None
    for (v,is_lead,_),y in zip(jobs,ys):
        y=y/np.sqrt((y[np.abs(y)>1e-4]**2).mean()); gain=1.5 if is_lead else .55*dict(s=.8,a=.9,t=.95,b=1.1)[v]; pan=.5 if is_lead else g.uniform(.15,.85)
        if is_lead: lead=y
        L+=gain*y*np.cos(pan*np.pi/2)*1.3; Rr+=gain*y*np.sin(pan*np.pi/2)*1.3
    L=L+.5*room(L,1); Rr=Rr+.5*room(Rr,2); k=.85/max(abs(L).max(),abs(Rr).max()); return np.stack([L*k,Rr*k],1),lead,mouth(score['s'],total),score,info,total
if __name__=='__main__':
    seed=int(sys.argv[1]); S,lead,mo,score,info,total=choir(seed)
    with wave.open(f'choir_{seed}.wav','wb') as w: w.setnchannels(2);w.setsampwidth(2);w.setframerate(R);w.writeframes((S*32767).astype('<i2').tobytes())
    mono=(S.mean(1)*32767).astype('<i2'); head=json.dumps(dict(rate=R,mouth=mo)).encode(); head+=b' '*(len(head)%2)
    open(f'choir_{seed}.msg','wb').write(struct.pack('<II',0x56494F58,len(head))+head+mono.tobytes())
    json.dump(dict(score=score,info=info,total=total,mouth=mo),open(f'choir_{seed}.json','w'),default=float); print(info,round(total,1),'s',len(mo),'places of the mouth',[(round(a,2),round(d,2),int(p),w) for a,d,p,w in score['s']][:12])
