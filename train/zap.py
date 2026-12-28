"""PyTorch re-implementation of tinyasr's Zapformer + TDT, with fake-quantised weights so training sees the shipped int4."""
import math, numpy as np, torch, torch.nn as nn, torch.nn.functional as F, tzf
class STE(torch.autograd.Function):
    @staticmethod
    def forward(c,w,s,lo): return torch.clamp(torch.round(w/s),lo,-lo-1)*s
    @staticmethod
    def backward(c,g): return g,None,None
class W(nn.Module):
    """A weight in the file's own quantisation grid (fixed scales)."""
    def __init__(self,t):
        super().__init__(); self.dims=t['dims']; self.isint=t['int']
        self.w=nn.Parameter(torch.tensor(tzf.f32(t).reshape(t['dims']),dtype=torch.float32))
        if t['int']:
            s=np.repeat(t['s'].astype('f4'),t['g'],1)[:,:t['k']].reshape(t['dims']); s=np.where(s==0,1e-8,s)
            self.register_buffer('s',torch.tensor(s,dtype=torch.float32)); self.lo=-8 if t['bits']==4 else -128
    def forward(self): return STE.apply(self.w,self.s,self.lo) if self.isint else self.w
def swash(x): return 0.25*F.softplus(4*x-1)-0.08*x-0.07831542175
def basis(t,dev):
    N=64; low=.001; lo=math.log(low); hi=math.log(1+low); f=np.zeros(N); k=np.arange(1,N); f[1:]=np.pi*(np.exp(lo+(hi-lo)*k/(N-1))-low)
    wl=np.empty(N); wr=np.empty(N); wl[1:]=f[1:]-f[:-1]; wl[0]=f[1]-f[0]; wr[:-1]=f[1:]-f[:-1]; wr[-1]=f[-1]-f[-2]; sf=.5*(wl+wr)
    d=np.arange(1,t)[:,None].astype(float); t2=d*d; c=f[None]
    re=((np.cos(c*d)-np.cos((c-wr)*d))/(wr*t2)+(np.cos(c*d)-np.cos((c+wl)*d))/(wl*t2))/sf
    im=((np.sin(c*d)-np.sin((c-wr)*d))/(wr*t2)+(np.sin(c*d)-np.sin((c+wl)*d))/(wl*t2))/sf
    z=np.zeros((1,2*N)); z[0,:N]=1; b=np.concatenate([np.concatenate([re,-im],1)[::-1],z,np.concatenate([re,im],1)])
    return torch.tensor(b.copy(),dtype=torch.float32,device=dev)
_B={}
class Zap(nn.Module):
    def __init__(self,m):
        super().__init__(); self.cfg=dict(m['cfg']); self.names=list(m['T']); self.P=nn.ModuleDict({k.replace('.','/'):W(t) for k,t in m['T'].items()}); self.pieces=m['pieces']
    def g(self,k): return self.P[k.replace('.','/')]()
    def lin(self,x,k,b=True): return F.linear(x,self.g(k+'.weight'),self.g(k+'.bias') if b else None)
    def rms(self,x,k):
        e=self.g(k+'.eps'); return x*self.g(k+'.scale')/(x.pow(2).mean(-1,keepdim=True)+(e*e).clamp(min=1e-12)).sqrt()
    def cmean(self,x): # causal mean over time (B,T,C)
        return x.cumsum(1)/torch.arange(1,x.shape[1]+1,device=x.device,dtype=x.dtype)[None,:,None]
    def ffn(self,x,p): return self.lin(F.silu(self.lin(x,p+'.in_proj')),p+'.out_proj')
    def attn(self,xq,xv,p,mask):
        B,T,_=xq.shape; H,Q,V,R=4,48,64,4
        z=self.lin(self.rms(xq,p+'.in_norm'),p+'.qkp_in_proj'); q,k,ph=z.split([H*Q,H*Q,H*R],-1)
        q=q.view(B,T,H,Q).transpose(1,2); k=k.view(B,T,H,Q).transpose(1,2); ph=ph.view(B,T,H,R).transpose(1,2)
        key=(T,str(xq.device)); 
        if key not in _B: _B[key]=basis(T,xq.device)
        rw=torch.einsum('hpf,lf->hpl',self.g(p+'.rel_pos.weight').view(H,R,-1),_B[key]); pos=torch.einsum('bhtp,hpl->bhtl',ph,rw)
        ix=(torch.arange(T,device=xq.device)[None]-torch.arange(T,device=xq.device)[:,None]+T-1)
        a=q@k.transpose(-1,-2)/math.sqrt(Q)+pos.gather(-1,ix[None,None].expand(B,H,T,T))
        a=a.masked_fill(~mask,-1000.).softmax(-1)
        v,gi,go=self.lin(xv,p+'.vg_in_proj').chunk(3,-1); v=v*gi.sigmoid(); wm=self.cmean(v)*self.g(p+'.weighted_mean.weights')
        o=(a@v.view(B,T,H,V).transpose(1,2)).transpose(1,2).reshape(B,T,H*V)
        return self.lin((o+wm)*go.sigmoid(),p+'.out_proj')
    def conv(self,x,p):
        a,g=self.lin(3*x,p+'.in_proj').chunk(2,-1); w=self.g(p+'.depthwise_conv.weight'); d,_,K=w.shape
        h=F.conv1d(F.pad(a.transpose(1,2),(K-1,0)),w,groups=d).transpose(1,2)+self.cmean(a)*self.g(p+'.weighted_mean.weights')
        return self.lin(F.silu(h*g.sigmoid()),p+'.out_proj')
    def seqnorm(self,x,p):
        bf=100*self.g(p+'.ballast_frames').abs(); br=self.g(p+'.ballast_rms'); n=torch.arange(1,x.shape[1]+1,device=x.device,dtype=x.dtype)[None,:,None]+bf
        run=x.pow(2).mean(-1,keepdim=True).cumsum(1)+bf*br*br
        return x*(self.g(p+'.scale')*(n/run.clamp(min=1e-12)).sqrt()+self.g(p+'.offset'))
    def layer(self,x,p,mask,conv):
        o=x; x=x+self.ffn(x,p+'.feed_forward1'); x=x+self.attn(o,x,p+'.self_attn',mask)
        if conv: x=x+self.conv(x,p+'.conv_module'); x=x+self.ffn(x,p+'.feed_forward2')
        return self.seqnorm(o+.25*(x-o),p+'.norm').clamp(-5,5)
    def embed(self,f):
        e='encoder_embed.'; g=self.g; x=f[:,None]
        x=swash(F.conv2d(x,g(e+'conv.0.weight'),g(e+'conv.0.bias'),padding=(0,1)))
        x=swash(F.conv2d(x,g(e+'conv.3.weight'),g(e+'conv.3.bias'),stride=2)); x=swash(F.conv2d(x,g(e+'conv.5.weight'),g(e+'conv.5.bias'),stride=(1,2)))
        c=e+'convnext.'; y=F.conv2d(x,g(c+'depthwise_conv.weight'),g(c+'depthwise_conv.bias'),padding=3,groups=128)
        y=F.conv2d(swash(F.conv2d(y,g(c+'pointwise_conv1.weight'),g(c+'pointwise_conv1.bias'))),g(c+'pointwise_conv2.weight'),g(c+'pointwise_conv2.bias')); x=x+y
        B,C,T,Fq=x.shape; return .15*self.lin(x.permute(0,2,1,3).reshape(B,T,C*Fq),e+'out')
    def encode(self,f,flen,chunk=0,left=128):
        """f (B,T,80) edge-padded; flen feature frames. -> (B,T',512), lengths at 25 Hz"""
        x=self.embed(f)+self.g('lang_embed.weight')[0]; tc=(flen-7)//2; D=4; Tp=-(-x.shape[1]//D)*D
        # each item: repeat its last frame past its end, as the runtime does
        ix=torch.minimum(torch.arange(Tp,device=x.device)[None],(tc-1)[:,None]); x=x.gather(1,ix[...,None].expand(-1,-1,x.shape[2])); B,T,d0=x.shape
        tp=-(-tc//D)*D
        for s in range(self.cfg['n_stacks']):
            b=f'encoder.encoders.{s}'; ds=self.cfg[f'downsampling_factor.{s}']; w=self.g(b+'.proj.weight'); y=F.linear(x.reshape(B,T//ds,d0*ds),w); t=T//ds
            ln=(tp//ds)[:,None]; i=torch.arange(t,device=x.device); mask=(i[None]<ln)[:,None,None,:]
            if chunk:
                c=chunk//ds; ci=i//c; L=left//chunk; mask=mask&((ci[None]<=ci[:,None])&(ci[None]>=ci[:,None]-L))[None,None]
            r=self.g(b+'.residual_scales'); by=r[0]*y; y=y*self.g(b+'.input_scale')
            for l in range(self.cfg[f'num_encoder_layers.{s}']):
                p=f'{b}.layers.{l}'; k=self.cfg[f'cnn_module_kernel.{s}']>0
                y=torch.utils.checkpoint.checkpoint(self.layer,y,p,mask,k,use_reentrant=False) if self.training and getattr(self,'ckpt',False) else self.layer(y,p,mask,k)
                by=by+r[l+1]*y
            x=x+F.linear(by,w.t().contiguous()).reshape(B,T,d0)
        x=x.reshape(B,T//2,2*d0); return self.rms(x,'encoder.out_norm'),-(-tc//2)
    def predict(self,ctx):
        """ctx (...,6) token ids -> (...,512) projected decoder output"""
        sh=ctx.shape[:-1]; e=self.g('decoder.embedding.weight')[ctx.reshape(-1,6)].transpose(1,2)
        h=F.relu(F.conv1d(e,self.g('decoder.conv.weight'),groups=128)); y=h[...,-1]
        dw=F.conv1d(h,self.g('decoder.conv2_dw.weight'),self.g('decoder.conv2_dw.bias'),groups=512)[...,0]
        v,g=self.lin(dw,'decoder.conv2_in').chunk(2,-1); y=y+self.g('decoder.conv2_gate.g')*self.lin(v*F.silu(g),'decoder.conv2_out',False)
        return self.lin(y+self.g('lang_dec.weight')[0],'joiner.decoder_proj').reshape(*sh,512)
    def joint(self,ep,dp):
        h=torch.tanh(ep+dp); return self.lin(h,'joiner.output_linear'),self.lin(h,'joiner.duration_linear')
    @torch.no_grad()
    def greedy(self,enc,n):
        ep=self.lin(enc,'joiner.encoder_proj'); out=[]
        for b in range(len(ep)):
            c=[0]*6; dp=self.predict(torch.tensor(c,device=ep.device)); i=0; run=0; o=[]
            while i<n[b]:
                l,d=self.joint(ep[b,i],dp); t=int(l.argmax())
                if t==0: i+=1+int(d[1:].argmax()); run=0
                else:
                    o.append((t,i)); c=c[1:]+[t]; dp=self.predict(torch.tensor(c,device=ep.device)); k=int(d.argmax()); run=run+1 if k==0 else 0
                    if run>=5: k=1; run=0
                    i+=k
            out.append(o)
        return out
    def export(self,m):
        import copy; m=copy.deepcopy(m)
        for k,t in m['T'].items():
            w=self.P[k.replace('.','/')].w.detach().cpu().numpy()
            if not t['int']: t['v']=w.reshape(-1).astype('f4'); continue
            s=np.repeat(t['s'].astype('f4'),t['g'],1)[:,:t['k']]; s=np.where(s==0,1e-8,s); lo=-8 if t['bits']==4 else -128
            t['q'][:,:t['k']]=np.clip(np.round(w.reshape(t['dims'][0],-1)/s),lo,-lo-1).astype('i1')
        return m
def fbank(x):
    """kaldi log-mel, snip_edges=False. x: (N,) float tensor in [-1,1] -> (T,80)"""
    n=len(x); T=(n+80)//160; i=torch.arange(T)[:,None]*160+80-200+torch.arange(400)[None]
    i=torch.where(i<0,-i-1,i); i=torch.where(i>=n,2*n-1-i,i).clamp(0,n-1); w=x[i]; w=w-w.mean(1,keepdim=True)
    w=torch.cat([w[:,:1]*.03,w[:,1:]-.97*w[:,:-1]],1); win=(.5-.5*torch.cos(2*math.pi*torch.arange(400,dtype=torch.float64)/399)).pow(.85).float()
    P=torch.fft.rfft(w*win,512).abs().pow(2)[:,:256]; return (P@_mel()).clamp(min=1.1920929e-07).log()
_M=None
def _mel():
    global _M
    if _M is None:
        m=lambda f:1127*np.log(1+f/700); lo,hi=m(20.),m(7600.); d=(hi-lo)/81; f=m(np.arange(256)*16000/512)
        _M=torch.tensor(np.stack([np.clip(np.minimum((f-(lo+b*d))/d,((lo+(b+2)*d)-f)/d),0,None) for b in range(80)],1),dtype=torch.float32)
    return _M
