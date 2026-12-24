// JavaScript copy of src/vm.rs, always with origin tracing. The web pages embed
// this file. check_vm.js proves that it matches the Rust version.

const N=128,HALF=64,MAX=8192;
const fresh=b=>({t:Uint8Array.from(b),o:Array.from({length:N},(_,i)=>i),ip:0,h0:0,h1:0,n:0,halt:null,early:false,w:{a:'',e:true,p:1,j:0}});
function match(t,from,dir){let d=0;for(let i=from;i>=0&&i<N;i+=dir){if(t[i]===91)d+=dir;else if(t[i]===93)d-=dir;else continue;if(d===0)return i}return -1}
function stuck(w,state){
  if(!w.e&&state===w.a)return true;
  if(w.e||w.j===0){w.p=w.e?1:2*w.p;w.j=w.p;w.a=state;w.e=false}
  w.j--;return false}
function copy(s,from,to){s.w.e=s.w.e||s.t[to]!==s.t[from]||s.o[to]!==s.o[from];s.t[to]=s.t[from];s.o[to]=s.o[from]}
function step(s){
  if(s.halt)return;
  if(s.n===MAX){s.halt='ReadLimit';return}
  if(s.ip===N){s.halt='TapeEnd';return}
  const c=String.fromCharCode(s.t[s.ip]);s.n++;
  if(c==='<')s.h0=(s.h0+N-1)%N;
  else if(c==='>')s.h0=(s.h0+1)%N;
  else if(c==='{')s.h1=(s.h1+N-1)%N;
  else if(c==='}')s.h1=(s.h1+1)%N;
  else if(c==='-'){s.t[s.h0]--;s.w.e=true}
  else if(c==='+'){s.t[s.h0]++;s.w.e=true}
  else if(c==='.')copy(s,s.h0,s.h1);
  else if(c===',')copy(s,s.h1,s.h0);
  else if(c==='['&&s.t[s.h0]===0){const m=match(s.t,s.ip,1);if(m<0){s.halt='UnmatchedBracket';return}s.ip=m}
  else if(c===']'&&s.t[s.h0]!==0){const m=match(s.t,s.ip,-1);if(m<0){s.halt='UnmatchedBracket';return}s.ip=m;
    if(stuck(s.w,[m,s.h0,s.h1].join())){s.halt='ReadLimit';s.early=true;return}}
  s.ip++}


if (typeof module !== 'undefined') { module.exports = { fresh, step }; }
