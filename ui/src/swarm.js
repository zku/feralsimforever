// A search, seen from outside. Every dot is a character that was tried. Height is its DPS. The best one so far stands in the
// middle, and a dot's direction and distance say which slots differ from it and how much. When a better one turns up, it
// becomes the middle and all the others move.
import * as T from 'three'
import {OrbitControls} from 'three/examples/jsm/controls/OrbitControls.js'
const MAX=24000,H=3.6,R=5.2,hash=(a,b)=>{let h=Math.imul(a^(b*0x9e3779b1),0x85ebca6b);h^=h>>>13;h=Math.imul(h,0xc2b2ae35);return((h^h>>>16)>>>0)/4294967296}
export class Swarm{
  constructor(canvas,labels,names){
    this.canvas=canvas;this.labels=labels;this.n=0;this.next=0;this.D=names.length;this.key=new Uint32Array(MAX*this.D);this.dps=new Float32Array(MAX);this.best=null;this.hi=2;this.sLo=-56;this.sHi=2;this.time=0
    const r=this.r=new T.WebGLRenderer({canvas,antialias:true,alpha:true});this.s=new T.Scene();this.cam=new T.PerspectiveCamera(36,2,.1,60);this.cam.position.set(8.6,5.6,9.2)
    this.orbit=new OrbitControls(this.cam,canvas);Object.assign(this.orbit,{enableDamping:true,autoRotate:true,autoRotateSpeed:.55,enablePan:false,minDistance:4,maxDistance:24,maxPolarAngle:1.5});this.orbit.target.set(0,1.15,0)
    const g=this.g=new T.BufferGeometry(),a=(n,k)=>{const x=new T.BufferAttribute(new Float32Array(MAX*k),k).setUsage(T.DynamicDrawUsage);g.setAttribute(n,x);return x}
    this.from=a('position',3);this.to=a('goal',3);this.hgt=a('dps',1);this.born=a('born',1);g.setDrawRange(0,0)
    this.u={uM:{value:1},uT:{value:0},uLo:{value:-30},uHi:{value:10},uH:{value:700}}
    const p=new T.Points(g,new T.ShaderMaterial({transparent:true,depthWrite:false,blending:T.AdditiveBlending,uniforms:this.u,
      vertexShader:`attribute vec3 goal;attribute float dps,born;uniform float uM,uT,uLo,uHi,uH;varying vec3 vC;
        void main(){float k=clamp((dps-uLo)/(uHi-uLo),0.,1.);k=k*k*(1.35-.35*k);vec3 p=mix(position,goal,smoothstep(0.,1.,uM));p.y=k*${H.toFixed(1)};float age=uT-born,f=exp(-age*2.2);
        vec3 c=mix(vec3(.14,.36,.6),vec3(.95,.38,.08),smoothstep(.12,.6,k));c=mix(c,vec3(1.,.83,.42),smoothstep(.75,1.,k));vC=c*(.62+.6*k)+vec3(.7,.85,1.)*f*.55;
        vec4 m=modelViewMatrix*vec4(p,1.);gl_PointSize=(.042+.05*k+.05*f)*uH/-m.z;gl_Position=projectionMatrix*m;}`,
      fragmentShader:'varying vec3 vC;void main(){float d=length(gl_PointCoord-.5);float a=smoothstep(.5,.12,d);gl_FragColor=vec4(vC*a,a);}'}));p.frustumCulled=false;this.s.add(p)
    // the floor: a spoke for each slot, rings for the heights
    const line=(pts,c,o)=>{const l=new T.Line(new T.BufferGeometry().setFromPoints(pts),new T.LineBasicMaterial({color:c,transparent:true,opacity:o}));this.s.add(l);return l}
    this.tags=names.map((n,i)=>{const a=i/this.D*Math.PI*2,p=new T.Vector3(Math.cos(a)*R,0,Math.sin(a)*R);line([new T.Vector3(0,0,0),p],'#46595e',.5);const d=document.createElement('div');d.className='tag';d.textContent=n;labels.append(d);return{d,p:p.clone().multiplyScalar(1.07)}})
    for(const q of[.35,.7,1])line([...Array(97)].map((_,i)=>new T.Vector3(Math.cos(i/96*6.2832)*R*q,0,Math.sin(i/96*6.2832)*R*q)),'#46595e',.38)
    this.beam=new T.Mesh(new T.CylinderGeometry(.012,.05,H,10,1,true).translate(0,H/2,0),new T.MeshBasicMaterial({color:'#ff9a3f',transparent:true,opacity:.55,blending:T.AdditiveBlending,depthWrite:false,side:T.DoubleSide}));this.s.add(this.beam)
    this.halo=new T.Mesh(new T.RingGeometry(.14,.17,40),new T.MeshBasicMaterial({color:'#ffd58a',transparent:true,side:T.DoubleSide}));this.halo.position.y=H;this.s.add(this.halo)
    this.top=document.createElement('div');this.top.className='tag top';labels.append(this.top);this.tags.push({d:this.top,p:new T.Vector3(0,H+.38,0)});this.pulse=9;this.size()
  }
  size(){const w=this.canvas.clientWidth||600,h=this.canvas.clientHeight||380,d=Math.min(devicePixelRatio||1,2);this.r.setPixelRatio(d);this.r.setSize(w,h,false);this.cam.aspect=w/h;this.cam.updateProjectionMatrix();this.u.uH.value=h*d*1.5;this.W=w;this.HH=h}
  place(i,o){
    let x=0,z=0;const b=this.best,k=i*this.D;if(b)for(let d=0;d<this.D;d++){const v=this.key[k+d];if(v!==b[d]){const a=(d+(hash(v,d+77)-.5)*.62)/this.D*Math.PI*2,q=.3+.9*hash(v,d);x+=Math.cos(a)*q;z+=Math.sin(a)*q}}
    const l=Math.hypot(x,z);if(l){const q=R*(1-Math.exp(-l*.85))/l;x*=q;z*=q}o[0]=x;o[1]=z
  }
  /// [DPS against the start, a number for each slot's choice ...]
  add(list){
    const o=[0,0];for(const v of list){const i=this.next;this.next=(i+1)%MAX;this.n=Math.max(this.n,i+1);this.dps[i]=v[0];for(let d=0;d<this.D;d++)this.key[i*this.D+d]=v[d+1];this.place(i,o)
      this.from.setXYZ(i,o[0],0,o[1]);this.to.setXYZ(i,o[0],0,o[1]);this.hgt.setX(i,v[0]);this.born.setX(i,this.time+Math.random()*.12)}
    if(list.length){for(const a of[this.from,this.to,this.hgt,this.born])a.needsUpdate=true;this.g.setDrawRange(0,this.n)}
  }
  lead(keys,dps,text){
    // start the move from wherever the dots are now
    const m=Math.min(1,this.u.uM.value),e=m*m*(3-2*m),o=[0,0];this.best=keys;for(let i=0;i<this.n;i++){this.from.setXYZ(i,this.from.getX(i)+(this.to.getX(i)-this.from.getX(i))*e,0,this.from.getZ(i)+(this.to.getZ(i)-this.from.getZ(i))*e);this.place(i,o);this.to.setXYZ(i,o[0],0,o[1])}
    this.from.needsUpdate=this.to.needsUpdate=true;this.u.uM.value=0;this.hi=dps;this.top.textContent=text;this.pulse=0
  }
  frame(dt){
    this.time+=dt;this.u.uT.value=this.time;this.u.uM.value=Math.min(1,this.u.uM.value+dt*1.5);this.pulse+=dt;const k=Math.min(1,dt*3);this.sHi+=(this.hi-this.sHi)*k;this.sLo+=(this.hi-58-this.sLo)*k;this.u.uHi.value=this.sHi;this.u.uLo.value=this.sLo
    this.halo.lookAt(this.cam.position);this.halo.scale.setScalar(1+2.6*Math.max(0,1-this.pulse*1.8));this.beam.material.opacity=.3+.6*Math.max(0,1-this.pulse)
    this.orbit.update(dt);this.r.render(this.s,this.cam);const v=new T.Vector3();for(const t of this.tags){v.copy(t.p).project(this.cam);t.d.style.transform=`translate(-50%,-50%) translate(${((v.x+1)/2*this.W).toFixed(1)}px,${((1-v.y)/2*this.HH).toFixed(1)}px)`}
  }
  dispose(){this.orbit.dispose();this.r.dispose();this.labels.replaceChildren()}
}
