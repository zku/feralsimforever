// A race of two cats as two trails of light. The whole fight is one shape, built at the start; the shaders show it up to
// the moment that is playing, so jumping in time costs nothing. Time runs along a wide arc. Height is damage against the
// average pace of both cats, so a big hit is a step up, waiting is a slope down, and the gap between the trails is the lead.
import * as T from 'three'
import {EffectComposer} from 'three/examples/jsm/postprocessing/EffectComposer.js'
import {RenderPass} from 'three/examples/jsm/postprocessing/RenderPass.js'
import {UnrealBloomPass} from 'three/examples/jsm/postprocessing/UnrealBloomPass.js'
import {OutputPass} from 'three/examples/jsm/postprocessing/OutputPass.js'

const clamp=(x,a=0,b=1)=>Math.max(a,Math.min(b,x)),ease=t=>t*t*(3-2*t),V=(x,y,z)=>new T.Vector3(x,y,z)
let seed=5;const rnd=()=>(seed=seed*16807%2147483647)/2147483647
const HUE=[new T.Color(1,.4,.06),new T.Color(.1,.5,1)],HOT=[new T.Color(1,.72,.34),new T.Color(.5,.85,1)],RIP=new T.Color(1,.05,.07),RAKE=new T.Color(1,.27,.42),RING=new T.Color(1,.86,.5)
const ADD={transparent:true,depthWrite:false,depthTest:false,blending:T.AdditiveBlending}
const after=(a,t,k)=>{let l=0,h=a.length;while(l<h){const m=l+h>>1;k(a[m])<=t?l=m+1:h=m}return l}

export class Trails{
  /// cats: [{E: events, en: energy points, bl: [rip, rake] stretches}], moments: [{t, d}], names of both.
  constructor(canvas,labels,{cats,end,moments,names,quality=1,mark=/^Shifting Power/}){
    this.canvas=canvas;this.labels=labels;this.end=end;this.c=cats;this.quality=quality;this.mark=mark;seed=5
    const r=this.r=new T.WebGLRenderer({canvas,antialias:quality>0,powerPreference:'high-performance'});r.toneMapping=T.NoToneMapping;
    // the shaders give the colours of the screen; nothing converts them again
    r.outputColorSpace=T.LinearSRGBColorSpace;r.setClearColor(new T.Color().setRGB(.018,.032,.043,T.LinearSRGBColorSpace))
    this.s=new T.Scene();this.cam=new T.PerspectiveCamera(40,2,.1,400);this.u={uNow:{value:-9},uPace:{value:1},uH:{value:700},uAll:{value:0},uClock:{value:0}}
    this.time=0;this.yaw=this.pitch=0;this.zoom=1;this.mode='fly';this.look=null;this.jolt=[0,0]
    this.shape();cats.forEach((_,i)=>{this.trail(i);this.bleeds(i)});this.sheet();this.sparks();this.rings();this.space()
    const tag=(cls,text)=>{const d=document.createElement('div');d.className=cls;d.textContent=text||'';labels.append(d);return d}
    this.heads=names.map((n,i)=>tag('tr head '+'yg'[i],n));this.pops=[...Array(9)].map(()=>tag('tr pop'))
    this.marks=moments.map(m=>{const d=tag('tr mark '+(m.d>0?'y':'g'),`${m.d>0?'You':'Rival'} +${Math.round(Math.abs(m.d)).toLocaleString('en-US')}`),i=m.d>0?0:1,t=Math.min(end,m.t+2.5);d.onclick=()=>{this.look=t;this.mode='look';this.zoom=1;this.onmode?.()};return{d,t,m,p:this.at(i,t,1.5)}})
    this.ticks=[];for(let t=0;t<end-8;t+=end>400?60:30)this.ticks.push({d:tag('tr tick',`${Math.floor(t/60)}:${String(t%60).padStart(2,'0')}`),t,p:this.pos(t,this.floor-.35,-2.4)})
    // hits worth a name: the top of what crits
    const big=cats.flatMap(c=>c.E.filter(e=>e.crit&&!/tick/.test(e.k)).map(e=>e.dmg)).sort((a,b)=>b-a);this.cut=big[Math.min(big.length-1,Math.floor(big.length*.22))]||1e9;this.named=cats.flatMap((c,i)=>c.E.filter(e=>e.crit&&e.dmg>=this.cut&&!/tick/.test(e.k)).map(e=>({i,e}))).sort((a,b)=>a.e.t-b.e.t)
    if(quality){this.comp=new EffectComposer(r);this.comp.addPass(new RenderPass(this.s,this.cam));this.bloom=new UnrealBloomPass(V(256,256),.26,.35,.42);this.comp.addPass(this.bloom);this.comp.addPass(new OutputPass())}
    this.hands();this.size()
  }
  // ---- the shape of the fight
  shape(){
    const{end,c}=this,N=this.N=Math.round(clamp(end*14,400,6000)),dt=this.dt=end/N,sum=c.map(x=>{let k=0,s=0;return[...Array(N+1)].map((_,i)=>{while(k<x.E.length&&x.E[k].t<=i*dt)s=x.E[k++].sum;return s})})
    const pace=(c[0].E.at(-1).sum+c[1].E.at(-1).sum)/2/end
    // a step takes half a second, so that it is a curve
    const w=Math.max(1,Math.round(.5/dt)),dev=sum.map(s=>s.map((_,i)=>{let a=0,b=0;for(let k=-w;k<=w;k++){const j=clamp(i+k,0,N),q=1-Math.abs(k)/(w+1);a+=(s[j]-pace*j*dt)*q;b+=q}return a/b}))
    const max=Math.max(...dev.flat().map(Math.abs),1);this.L=clamp(18+.205*end,24,125);this.R=this.L/2.15;this.k=clamp(7.4/max,0,.0022);this.rise=this.L*.075
    this.y=dev.map(d=>d.map((v,i)=>v*this.k+this.rise*i/N));this.floor=Math.min(...this.y.flat())-1.5;this.sum=sum;this.lead=sum[0].map((v,i)=>v-sum[1][i])
    this.en=c.map(x=>[...Array(N+1)].map((_,i)=>{const t=i*dt;if(x.at)return 100*x.at(t)/x.max;const k=after(x.en,t,e=>e[0])-1,l=x.en[Math.max(0,k)];return Math.min(100,l[1]+10*Math.max(0,t-Math.max(0,l[0])))}))
  }
  pos(t,y,s){const a=(t/this.end-.5)*this.L/this.R,r=this.R+s;return V(r*Math.sin(a),y,this.R-r*Math.cos(a))}
  yAt(i,t){const x=clamp(t/this.end)*this.N,k=Math.min(this.N-1,Math.floor(x));return this.y[i][k]+(this.y[i][k+1]-this.y[i][k])*(x-k)}
  // you run on the inside of the arc, your rival on the outside
  at(i,t,up=0,out=0){return this.pos(t,this.yAt(i,t)+up,(i?1:-1)*(1.05+out))}
  add(m){m.frustumCulled=false;this.s.add(m);return m}
  /// A band along points that always faces the viewer. Each point: [position, time, brightness, width, colour].
  band(P,breaks=[],soft=1){
    const n=P.length,p=new Float32Array(n*6),q=new Float32Array(n*6),d=new Float32Array(n*8),c=new Float32Array(n*6),ix=[],cut=new Set(breaks)
    for(let i=0;i<n;i++){const a=P[i],b=cut.has(i)||!i?a:P[i-1],e=cut.has(i+1)||i==n-1?a:P[i+1],g=V().subVectors(e[0],b[0]).normalize();for(let s=0;s<2;s++){const j=i*2+s;p.set([a[0].x,a[0].y,a[0].z],j*3);q.set([g.x,g.y,g.z],j*3);d.set([a[1],a[2],a[3],s*2-1],j*4);c.set([a[4].r,a[4].g,a[4].b],j*3)}if(i&&!cut.has(i))ix.push(i*2-2,i*2-1,i*2,i*2-1,i*2+1,i*2)}
    const g=new T.BufferGeometry();g.setAttribute('position',new T.BufferAttribute(p,3));g.setAttribute('dir',new T.BufferAttribute(q,3));g.setAttribute('dat',new T.BufferAttribute(d,4));g.setAttribute('color',new T.BufferAttribute(c,3));g.setIndex(ix)
    return this.add(new T.Mesh(g,new T.ShaderMaterial({...ADD,side:T.DoubleSide,uniforms:{...this.u,uSoft:{value:soft}},
      vertexShader:`attribute vec3 dir,color;attribute vec4 dat;uniform float uNow,uPace;varying vec3 vC;varying float vT,vB,vS;
        void main(){vC=color;vT=dat.x;vB=dat.y;vS=dat.w;vec4 m=modelViewMatrix*vec4(position,1.);vec2 t=(modelViewMatrix*vec4(dir,0.)).xy;t=length(t)>1e-4?normalize(t):vec2(1.,0.);
        float age=(uNow-dat.x)/uPace;m.xy+=vec2(-t.y,t.x)*dat.w*dat.z*(1.+1.1*exp(-max(0.,age)*2.6));gl_Position=projectionMatrix*m;}`,
      fragmentShader:`uniform float uNow,uPace,uSoft,uAll;varying vec3 vC;varying float vT,vB,vS;void main(){float age=(uNow-vT)/uPace;if(age<0.)discard;float x=abs(vS),core=exp(-x*x*38.),glow=pow(max(0.,1.-x),2.4)*uSoft;
        float f=exp(-age*2.2);vec3 c=vC*(core*.95+glow*.2)*vB+mix(vC,vec3(1.),.6)*core*(vB*vB*.2+f*.55);gl_FragColor=vec4(c*mix(.8,1.,uAll),1.);}`})))
  }
  trail(i){
    const P=[],C=new T.Color();for(let k=0;k<=this.N;k++){const e=this.en[i][k],t=k*this.dt;C.copy(HUE[i]);if(e>=96)C.lerp(new T.Color(1,1,1),.72);P.push([this.at(i,t),t,.2+.95*Math.pow(e/100,1.25),.135,C.clone()])}
    this.band(P)
    // a curtain hangs from it, like northern lights
    const n=this.N+1,p=new Float32Array(n*6),d=new Float32Array(n*6),ix=[];for(let k=0;k<n;k++){const t=k*this.dt,a=this.at(i,t),h=1.5+.55*Math.sin(t*.8+i*2)+.4*Math.sin(t*2.1);p.set([a.x,a.y,a.z,a.x,Math.max(this.floor,a.y-h),a.z],k*6);d.set([t,1,this.en[i][k]/100,t,0,this.en[i][k]/100],k*6);if(k)ix.push(k*2-2,k*2-1,k*2,k*2-1,k*2+1,k*2)}
    const g=new T.BufferGeometry();g.setAttribute('position',new T.BufferAttribute(p,3));g.setAttribute('dat',new T.BufferAttribute(d,3));g.setIndex(ix)
    this.add(new T.Mesh(g,new T.ShaderMaterial({...ADD,side:T.DoubleSide,uniforms:{...this.u,uC:{value:HUE[i]}},vertexShader:'attribute vec3 dat;varying vec3 vD;void main(){vD=dat;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}',
      fragmentShader:'uniform float uNow,uClock;uniform vec3 uC;varying vec3 vD;void main(){if(vD.x>uNow)discard;float s=.55+.45*sin(vD.x*5.3+sin(vD.x*1.7+uClock*.5)*2.);gl_FragColor=vec4(uC*pow(max(0.,vD.y),2.1)*(.05+.13*vD.z)*s,1.);}'})))
  }
  bleeds(i){
    // red threads under the trail; where one is missing the boss was not bleeding
    this.c[i].bl.forEach((list,j)=>{
      const P=[],br=[];for(const[a,b]of list){if(b-a<.3)continue;br.push(P.length);const n=Math.max(4,Math.ceil((b-a)*7));for(let k=0;k<=n;k++){const t=a+(b-a)*k/n,q=Math.min(1,k/2,(n-k)/2);P.push([this.at(i,Math.min(t,this.end),-.52-.27*j+.045*Math.sin(t*4.4+j*2),.1),t,.35+.45*q,(j?.055:.075)*(.35+.65*q),j?RAKE:RIP])}}
      if(P.length)this.band(P,br,.8)
    })
  }
  sheet(){
    // threads between the two trails, one for each half second, in the colour of whoever leads
    const max=Math.max(...this.lead.map(Math.abs),1),p=[],d=[],c=[];for(let t=.5;t<this.end;t+=.5){const l=this.lead[Math.min(this.N,Math.round(t/this.dt))],o=l>=0?0:1,b=.05+.3*Math.pow(Math.abs(l)/max,.8),A=this.at(0,t),B=this.at(1,t);p.push(A.x,A.y,A.z,B.x,B.y,B.z);d.push(t,b*(o?.25:1),t,b*(o?1:.25));c.push(...HUE[o].toArray(),...HUE[o].toArray())}
    const g=new T.BufferGeometry();g.setAttribute('position',new T.Float32BufferAttribute(p,3));g.setAttribute('dat',new T.Float32BufferAttribute(d,2));g.setAttribute('color',new T.Float32BufferAttribute(c,3))
    this.add(new T.LineSegments(g,new T.ShaderMaterial({...ADD,uniforms:this.u,vertexShader:'attribute vec2 dat;attribute vec3 color;varying vec2 vD;varying vec3 vC;void main(){vD=dat;vC=color;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}',fragmentShader:'uniform float uNow,uPace;varying vec2 vD;varying vec3 vC;void main(){float a=(uNow-vD.x)/uPace;if(a<0.)discard;gl_FragColor=vec4(vC*vD.y*(1.+3.*exp(-a*2.)),1.);}'})))
  }
  sparks(){
    // every hit is a point; the larger ones burst, and the burst stays standing like a dandelion
    const o=[],v=[],d=[],c=[],lp=[],lv=[],ld=[],lc=[],put=(p,w,t,s,b,k,col)=>{o.push(p.x,p.y,p.z);v.push(w.x,w.y,w.z);d.push(t,s,b,k);c.push(col.r,col.g,col.b)},Z=V(0,0,0)
    this.c.forEach((x,i)=>{for(const e of x.E){if(!e.dmg)continue;const p=this.at(i,e.t),tick=/tick/.test(e.k),j=e.k[1]=='a'?1:0
      if(tick){const q=this.at(i,e.t,-.52-.27*j+.045*Math.sin(e.t*4.4+j*2),.1);put(q,Z,e.t,e.crit?.17:.11,.75,2,j?RAKE:RIP);continue}
      const m=Math.sqrt(e.dmg/1000);put(p,Z,e.t,.1+.42*m*(e.crit?1.25:.8),e.crit?1.05:.5,2.6,e.crit?HOT[i]:HUE[i])
      const n=Math.round(e.dmg/(e.crit?22:75)*(this.quality?1:.5)),big=e.crit?1:.5;if(e.k=='Auto attack'&&!e.crit||n<4)continue
      const out=this.at(i,e.t,0,1).sub(p).normalize(),up=V(0,1,0);for(let q=0;q<Math.min(n,110);q++){const w=V(rnd()*2-1,rnd()*2-1,rnd()*2-1).normalize();if(w.dot(out)<-.25)w.addScaledVector(out,-1.6*w.dot(out));w.addScaledVector(up,.35).normalize().multiplyScalar((.35+1.25*m)*big*(.62+.38*Math.sqrt(rnd())))
        put(p,w,e.t,(.028+.035*rnd())*(1+.5*m),.55+.4*rnd(),1.6,rnd()<.3?HOT[i]:HUE[i]);if(e.crit&&m>.55){for(const f of[.06,1]){lp.push(p.x,p.y,p.z);lv.push(w.x*f,w.y*f,w.z*f);ld.push(e.t,f<.5?.32:.0);lc.push(HUE[i].r,HUE[i].g,HUE[i].b)}}}}})
    const FLY='float a=max(0.,uNow-dat.x)/uPace,g=1.-exp(-a*3.4);vec3 p=position+vel*g;p.y-=.1*g*dot(vel,vel);p+=.02*sin(uClock*.9+position.yzx*9.+vel.zxy*7.)*g;'
    const G=(o,v,d,k,c)=>{const g=new T.BufferGeometry();g.setAttribute('position',new T.Float32BufferAttribute(o,3));g.setAttribute('vel',new T.Float32BufferAttribute(v,3));g.setAttribute('dat',new T.Float32BufferAttribute(d,k));g.setAttribute('color',new T.Float32BufferAttribute(c,3));return g}
    this.add(new T.Points(G(o,v,d,4,c),new T.ShaderMaterial({...ADD,uniforms:this.u,vertexShader:`attribute vec3 vel,color;attribute vec4 dat;uniform float uNow,uPace,uH,uClock;varying vec3 vC;void main(){${FLY}
      float f=exp(-a*4.5);vC=color*dat.z*(.42+dat.w*.75*f)+vec3(1.)*f*.22*step(2.5,dat.w);vec4 m=modelViewMatrix*vec4(p,1.);gl_PointSize=uNow<dat.x?0.:max(1.3,dat.y*(1.+dat.w*.8*f)*uH/-m.z);gl_Position=uNow<dat.x?vec4(9.,9.,9.,1.):projectionMatrix*m;}`,
      fragmentShader:'varying vec3 vC;void main(){float d=length(gl_PointCoord-.5)*2.;if(d>1.)discard;gl_FragColor=vec4(vC*(exp(-d*d*11.)+.13*pow(max(0.,1.-d),2.)),1.);}'})))
    if(lp.length)this.add(new T.LineSegments(G(lp,lv,ld,2,lc),new T.ShaderMaterial({...ADD,uniforms:this.u,vertexShader:`attribute vec3 vel,color;attribute vec2 dat;uniform float uNow,uPace,uClock;varying vec3 vC;void main(){${FLY}vC=color*dat.y*(.5+2.2*exp(-a*3.));gl_Position=uNow<dat.x?vec4(9.,9.,9.,1.):projectionMatrix*modelViewMatrix*vec4(p,1.);}`,fragmentShader:'varying vec3 vC;void main(){gl_FragColor=vec4(vC,1.);}'})))
  }
  rings(){
    // Shifting Power, or a rogue's cooldowns: a ring around the trail
    const L=this.c.flatMap((x,i)=>x.E.filter(e=>this.mark.test(e.k)).map(e=>[i,e.t]));if(!L.length)return
    const g=new T.InstancedBufferGeometry(),b=new T.RingGeometry(.86,1,64,1);g.index=b.index;g.setAttribute('position',b.attributes.position);g.setAttribute('uv',b.attributes.uv);const t=[],M=[],c=[],o=new T.Object3D()
    for(const[i,s]of L){const p=this.at(i,s);o.position.copy(p);o.lookAt(this.at(i,Math.min(this.end,s+.4)).setY(p.y+.0));o.updateMatrix();M.push(...o.matrix.elements);t.push(s);c.push(...RING.clone().lerp(HUE[i],.35).toArray())}
    g.setAttribute('born',new T.InstancedBufferAttribute(new Float32Array(t),1));g.setAttribute('col',new T.InstancedBufferAttribute(new Float32Array(c),3));for(let k=0;k<4;k++){const a=new Float32Array(t.length*4);t.forEach((_,i)=>a.set(M.slice(i*16+k*4,i*16+k*4+4),i*4));g.setAttribute('m'+k,new T.InstancedBufferAttribute(a,4))}g.instanceCount=t.length
    this.add(new T.Mesh(g,new T.ShaderMaterial({...ADD,side:T.DoubleSide,uniforms:this.u,vertexShader:`attribute vec4 m0,m1,m2,m3;attribute float born;attribute vec3 col;uniform float uNow,uPace;varying vec3 vC;varying float vR;void main(){float a=(uNow-born)/uPace;vR=length(position.xy);
      float s=.33+.95*exp(-max(a,0.)*3.)*(1.-exp(-max(a,0.)*16.));vC=col*(.42+2.6*exp(-max(a,0.)*3.2));gl_Position=a<0.?vec4(9.,9.,9.,1.):projectionMatrix*modelViewMatrix*mat4(m0,m1,m2,m3)*vec4(position*s,1.);}`,fragmentShader:'varying vec3 vC;varying float vR;void main(){float x=(vR-.93)/.07;gl_FragColor=vec4(vC*.8*exp(-x*x*5.),1.);}'})))
  }
  space(){
    // a faint floor to measure by, and dust
    const line=(P,o)=>this.add(new T.Line(new T.BufferGeometry().setFromPoints(P),new T.LineBasicMaterial({color:new T.Color().setRGB(.36,.5,.55,T.LinearSRGBColorSpace),opacity:o,...ADD}))),y=this.floor
    for(const s of[-2.4,0,2.4])line([...Array(121)].map((_,i)=>this.pos(this.end*i/120,y,s)),s?.22:.1);const st=this.end>400?30:10;for(let t=0;t<=this.end;t+=st)line([this.pos(t,y,-2.4),this.pos(t,y,2.4)],t%(st*3)?.12:.4)
    const p=[],a=[];for(let i=0;i<1500;i++){const t=(rnd()*1.7-.35)*this.end,q=this.pos(t,this.floor-6+rnd()*26,-16+rnd()*48);p.push(q.x,q.y,q.z);a.push(rnd())}
    const g=new T.BufferGeometry();g.setAttribute('position',new T.Float32BufferAttribute(p,3));g.setAttribute('a',new T.Float32BufferAttribute(a,1));this.add(new T.Points(g,new T.ShaderMaterial({...ADD,uniforms:this.u,vertexShader:'attribute float a;uniform float uH,uClock;varying float vA;void main(){vec4 m=modelViewMatrix*vec4(position,1.);vA=(.12+.3*a*a)*(.7+.3*sin(uClock*(.4+a)+a*40.));gl_PointSize=max(1.,(.02+.04*a)*uH/-m.z);gl_Position=projectionMatrix*m;}',fragmentShader:'varying float vA;void main(){float d=length(gl_PointCoord-.5)*2.;gl_FragColor=vec4(vec3(.5,.72,.85)*vA*max(0.,1.-d),1.);}'})))
    // the two heads
    const h=new T.BufferGeometry();h.setAttribute('position',new T.BufferAttribute(new Float32Array(6),3));h.setAttribute('color',new T.Float32BufferAttribute([...HOT[0].toArray(),...HOT[1].toArray()],3));h.setAttribute('s',new T.BufferAttribute(new Float32Array(2),1))
    this.hg=h;this.hm=this.add(new T.Points(h,new T.ShaderMaterial({...ADD,uniforms:this.u,vertexShader:'attribute float s;attribute vec3 color;uniform float uH;varying vec3 vC;void main(){vC=color;vec4 m=modelViewMatrix*vec4(position,1.);gl_PointSize=s*uH/-m.z;gl_Position=projectionMatrix*m;}',fragmentShader:'varying vec3 vC;void main(){float d=length(gl_PointCoord-.5)*2.;gl_FragColor=vec4(vC*(exp(-d*d*22.)*1.6+.3*pow(max(0.,1.-d),3.)),1.);}'})))
  }
  // ---- the camera: it flies by itself, and dragging and scrolling turn it from there
  hands(){
    const c=this.canvas,P=new Map();let gap=0;c.style.cursor='grab'
    const down=e=>{c.setPointerCapture(e.pointerId);P.set(e.pointerId,[e.clientX,e.clientY]);gap=0},move=e=>{const o=P.get(e.pointerId);if(!o)return
      if(P.size==2){P.set(e.pointerId,[e.clientX,e.clientY]);const[a,b]=[...P.values()],g=Math.hypot(a[0]-b[0],a[1]-b[1]);if(gap)this.zoom=clamp(this.zoom*gap/g,.22,2.6);gap=g;return}
      this.yaw-=(e.clientX-o[0])*.005;this.pitch=clamp(this.pitch+(e.clientY-o[1])*.004,-1.1,1.25);P.set(e.pointerId,[e.clientX,e.clientY])},up=e=>{P.delete(e.pointerId);gap=0}
    c.addEventListener('pointerdown',down);c.addEventListener('pointermove',move);c.addEventListener('pointerup',up);c.addEventListener('pointercancel',up);c.addEventListener('wheel',e=>{e.preventDefault();this.zoom=clamp(this.zoom*Math.exp(e.deltaY*.0011),.22,2.6)},{passive:false});c.addEventListener('dblclick',()=>{this.yaw=this.pitch=0;this.zoom=1})
  }
  view(m){this.mode=m;this.look=null;this.yaw=this.pitch=0;this.zoom=1}
  aim(t){
    const now=clamp(t,0,this.end),near=x=>{const a=(x/this.end-.5)*this.L/this.R;return a},q={}
    if(this.mode=='whole'){const a=this.cam.aspect,top=this.top??=Math.max(...this.y[0].concat(this.y[1])),d=Math.max(this.L*1.36/(.728*Math.min(a,2.6))*.8,(top-this.floor)*2.1,13);q.c=this.pos(this.end/2,(top+this.floor)/2+.4,-this.L*.13);q.az=.22*Math.sin(this.time*.13);q.el=.2+.05*Math.sin(this.time*.09);q.d=d}
    else{const x=this.mode=='look'?this.look:now,lag=this.mode=='look'?0:1.7*this.end/this.L,s=clamp(x-lag,-3,this.end);q.c=this.pos(s,(this.yAt(0,x)+this.yAt(1,x))/2*.75+(this.yAt(0,Math.max(0,x-4))+this.yAt(1,Math.max(0,x-4)))/8,0);q.az=-near(s)+(this.mode=='look'?.25:.5+.2*Math.sin(this.time*.17));q.el=.21+.09*Math.sin(this.time*.12+1);q.d=(this.mode=='look'?6.2:8.8+.7*Math.sin(this.time*.1))*(this.cam.aspect<1.2?1.35:1);if(t<0)q.d+=4*ease(clamp(-t/1.6))}
    return q
  }
  size(){const w=this.canvas.clientWidth||800,h=this.canvas.clientHeight||450,d=this.quality?Math.min(devicePixelRatio||1,this.quality>1?2:1.5):1;this.r.setPixelRatio(d);this.r.setSize(w,h,false);if(this.comp){this.comp.setPixelRatio(d);this.comp.setSize(w,h)}this.cam.aspect=w/h;this.cam.updateProjectionMatrix();this.u.uH.value=h*d*1.4;this.W=w;this.HH=h}
  /// Draws the fight at time t. `pace` is how many seconds of it pass in one.
  frame(dt,{t,pace=1}){
    this.time+=dt;const u=this.u,now=Math.min(t,this.end);u.uNow.value=t<0?-9:t>=this.end?this.end+3*pace+(this.time-(this.done??=this.time)):now;if(t<this.end)this.done=undefined;u.uPace.value=pace;u.uClock.value=this.time;u.uAll.value+=((this.mode=='whole'?1:0)-u.uAll.value)*Math.min(1,dt*2)
    // heads
    const hp=this.hg.attributes.position,hs=this.hg.attributes.s,H=[0,1].map(i=>{const p=this.at(i,Math.max(0,now));hp.setXYZ(i,p.x,p.y,p.z);const E=this.c[i].E,k=after(E,now,e=>e.t);let j=0;for(let q=k-1;q>=0&&now-E[q].t<1.2*pace;q--)j+=Math.sqrt(E[q].dmg/1000)*Math.exp(-(now-E[q].t)/pace*5);hs.setX(i,t<0?.5:t>=this.end?.9:.75+.9*Math.min(1.6,j));return p});hp.needsUpdate=hs.needsUpdate=true
    // camera: glide to where it should be, then add what the hand did
    const q=this.aim(t),f=this.now;if(!f)this.now={...q,c:q.c.clone()};else{const k=1-Math.exp(-dt*(this.mode=='fly'&&this.settled?5:1.9));f.c.lerp(q.c,k);for(const n of['az','el','d'])f[n]+=(q[n]-f[n])*k;this.settled=f.c.distanceTo(q.c)<1.2}
    const n=this.now,az=n.az+this.yaw,el=clamp(n.el+this.pitch,-1.35,1.5),d=n.d*this.zoom;this.cam.position.set(n.c.x+Math.sin(az)*Math.cos(el)*d,n.c.y+Math.sin(el)*d,n.c.z+Math.cos(az)*Math.cos(el)*d);this.cam.lookAt(n.c)
    if(this.comp)this.comp.render();else this.r.render(this.s,this.cam)
    // words
    this.cam.updateMatrixWorld();const v=V(),place=(e,p,o,s=1)=>{v.copy(p).project(this.cam);const on=v.z<1&&Math.abs(v.x)<1.15&&Math.abs(v.y)<1.1&&o>.01;e.style.opacity=on?o:0;e.style.pointerEvents=on&&o>.3?'':'none';if(on)e.style.transform=`translate(-50%,-50%) translate(${((v.x+1)/2*this.W).toFixed(1)}px,${((1-v.y)/2*this.HH).toFixed(1)}px) scale(${s.toFixed(2)})`}
    const fly=this.mode!='whole';H.forEach((p,i)=>place(this.heads[i],p.clone().add(V(0,H[i].y>=H[1-i].y?.62:-.75,0)),t<0?0:fly&&t>=this.end?0:.95))
    for(const m of this.ticks)place(m.d,m.p,t<m.t?0:.55);for(const m of this.marks)place(m.d,m.p,now<m.m.t+4.5?0:this.mode=='whole'||this.mode=='look'?.95:.0)
    let k=after(this.named,now,x=>x.e.t)-1;for(const e of this.pops){const x=this.named[k--],a=x&&t<this.end&&t>=0?(now-x.e.t)/pace:9;if(a<1.5){const y=`${x.e.g||x.e.k} ${Math.round(x.e.dmg).toLocaleString('en-US')}`;if(e.textContent!=y){e.textContent=y}e.className='tr pop '+'yg'[x.i];place(e,this.at(x.i,x.e.t,.55+.75*Math.min(1,a)+.35*Math.sqrt(x.e.dmg/1000),.2),clamp((1.5-a)*2.2),a<.1?.6+5.5*a:a<.22?1.15-(a-.1)*1.25:1)}else e.style.opacity=0}
  }
  dispose(){this.r.dispose();this.labels.replaceChildren()}
}
