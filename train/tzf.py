"""Read/write tinyasr .tzf (TZF3-7) byte-exactly."""
import struct, numpy as np
def load(path):
    b=open(path,'rb').read(); p=4
    def u(f):
        nonlocal p; n=struct.calcsize(f); v=struct.unpack_from(f,b,p)[0]; p+=n; return v
    def s():
        nonlocal p; n=u('<H'); v=b[p:p+n].decode(); p+=n; return v
    cfg=[(s(),u('<i')) for _ in range(u('<I'))]; txt=[(s(),s()) for _ in range(u('<I'))]; T={}
    for _ in range(u('<I')):
        k=s(); it=u('B'); d=[u('<I') for _ in range(u('B'))]; n=int(np.prod(d)) if d else 1
        if not it:
            p+=-p%4; T[k]=dict(dims=d,int=0,v=np.frombuffer(b,'<f4',n,p).copy()); p+=4*n; continue
        bits,g,st=u('B'),u('<I'),u('B'); p+=-p%4; k0=n//d[0]; row=-(-k0//g)*g; t=d[0]*row
        if bits==8: q=np.frombuffer(b,'i1',t,p).copy(); p+=t
        else:
            r=np.frombuffer(b,'u1',(t+1)//2,p); p+=(t+1)//2; q=np.empty(2*len(r),'i1'); q[0::2]=(r&15).astype('i1')-8; q[1::2]=(r>>4).astype('i1')-8; q=q[:t]
        p+=-p%4; ns=t//g; ty='<f2' if st==1 else '<f4'; sc=np.frombuffer(b,ty,ns,p).copy(); p+=ns*(2 if st==1 else 4)
        T[k]=dict(dims=d,int=1,bits=bits,g=g,st=st,q=q.reshape(d[0],row),s=sc.reshape(d[0],-1),k=k0)
    pieces=[s() for _ in range(u('<I'))]
    return dict(magic=b[:4],cfg=cfg,txt=txt,T=T,pieces=pieces,tail=b[p:])
def f32(t):
    if not t['int']: return t['v'].reshape(t['dims'])
    w=t['q'].astype('f4')*np.repeat(t['s'].astype('f4'),t['g'],1); return w[:,:t['k']].reshape(t['dims'])
def save(m,path):
    o=bytearray(m['magic'])
    def s(x): e=x.encode(); return struct.pack('<H',len(e))+e
    def al(): o.extend(b'\0'*(-len(o)%4))
    o+=struct.pack('<I',len(m['cfg'])); [o.extend(s(k)+struct.pack('<i',v)) for k,v in m['cfg']]
    o+=struct.pack('<I',len(m['txt'])); [o.extend(s(k)+s(v)) for k,v in m['txt']]
    o+=struct.pack('<I',len(m['T']))
    for k,t in m['T'].items():
        o+=s(k)+struct.pack('BB',t['int'],len(t['dims']))+struct.pack('<%dI'%len(t['dims']),*t['dims'])
        if not t['int']: al(); o+=t['v'].astype('<f4').tobytes(); continue
        o+=struct.pack('<BIB',t['bits'],t['g'],t['st']); al(); q=t['q'].reshape(-1)
        if t['bits']==8: o+=q.astype('i1').tobytes()
        else:
            u=(q.astype('i2')+8).astype('u1'); u=np.append(u,8).astype('u1') if len(u)%2 else u; o+=(u[0::2]|(u[1::2]<<4)).astype('u1').tobytes()
        al(); o+=t['s'].astype('<f2' if t['st']==1 else '<f4').tobytes()
    o+=struct.pack('<I',len(m['pieces'])); [o.extend(s(x)) for x in m['pieces']]; o+=m['tail']
    open(path,'wb').write(o)
