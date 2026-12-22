const W=1280,H=720,cv=document.getElementById('gioco'),g=cv.getContext('2d');
const SQC=['#2e7bff','#ff3fd0','#16d9c5','#c9a0ff'],GREY='#8a8a8a',DARK='#242d24';
const NM={m:['Dario','Ivo','Marek','Teo','Bruno','Kofi','Anton','Elia','Rashid','Nils','Oscar','Pavel','Joao','Sandro','Hiro','Luca'],
 f:['Mira','Nadia','Greta','Iris','Ayo','Lena','Zoe','Marta','Suna','Vera','Kaya','Olga','Rosa','Ines','Dunja','Amal']};
const CO=['Okafor','Brandt','Ferri','Novak','Moretti','Sato','Haddad','Lind','Costa','Varga','Diallo','Reyes','Kovac','Serra','Petrov','Amin','Falk','Rinaldi','Osei','Bauer','Marin','Tran','Weiss','Conti'];
// portrait [row, column] on the sheet, sex, job, level, health, experience
const TEAM=[
[[[3,0],'m','eng',2,.82,.55],[[0,2],'m','rifle',3,1,1],[[2,3],'f','scout',2,.9,.3],[[3,3],'f','medic',2,.6,.7]],
[[[4,5],'m','mg',2,1,.2],[[0,0],'f','sniper',1,1,.45],[[1,4],'m','at',2,.22,.6],[[4,1],'f','recruit',0,1,1,1]],
[[[1,2],'m','rifle',1,.7,.4],[[5,3],'f','eng',1,1,.1]],
[[[4,3],'m','eng',3,1,1],[[2,5],'f','medic',3,.95,1],[[5,1],'m','scout',3,.5,1],[[4,2],'f','sniper',2,1,.8]]];
let seed=7;const rnd=()=>(seed=(seed*16807)%2147483647)/2147483647,pick=a=>a[Math.floor(rnd()*a.length)];
const used=new Set();
function name(sex){for(;;){const a=pick(NM[sex]),b=pick(CO);if(!used.has(a)&&!used.has(b)){used.add(a).add(b);return a+' '+b}}}
const men=TEAM.map((q,s)=>q.map(([at,sex,job,lv,hp,xp,ready],j)=>({s,j,at,sex,job,lv,hp,xp,ready,name:name(sex),cd:{}})));
men[0][0].cd.toolbox=38;
const heard=s=>s!==2,tintOf=s=>heard(s)?SQC[s]:GREY;
const cardX=(s,j)=>160+272*s+64*j,CY=624;
const S={mouse:[-99,-99],open:null,rest:null,restT:0,leave:0,aim:null,menu:null,sel:0,marks:[],orders:0,stopped:0,radio:['Squadra 1:','passa sopra un soldato qui in basso.'],down:null,intro:true};
const sp={};const cache={};
function tinted(n,c){const k=n+c;if(cache[k])return cache[k];const i=sp[n],o=document.createElement('canvas');o.width=i.width;o.height=i.height;const x=o.getContext('2d');x.drawImage(i,0,0);x.globalCompositeOperation='multiply';x.fillStyle=c;x.fillRect(0,0,o.width,o.height);x.globalCompositeOperation='destination-in';x.drawImage(i,0,0);return cache[k]=o}
const PAL={'#':'#000','w':'#fff','r':'#ff2424','y':'#fff23d','g':'#4dff3d','b':'#5aa2ff','o':'#ff8a2a'};
function icon(c,n,x,y,dim){const k='i'+n+(dim||'');let o=cache[k];
 if(!o){o=document.createElement('canvas');o.width=o.height=28;const q=o.getContext('2d'),r=ICONS[n].split('\n'),at=(a,b)=>(r[b]||'')[a]||'.';
  for(let b=-1;b<13;b++)for(let a=-1;a<13;a++){let ch=at(a,b),f=null;if(ch!=='.')f=dim?(ch==='#'?'#111':dim):PAL[ch];else{for(let v=-1;v<2&&!f;v++)for(let u=-1;u<2;u++){const e=at(a+u,b+v);if(e!=='.'){f=e==='#'||e==='w'?(dim||'#fff'):'#000';if(e==='#')break}}}
   if(f){q.fillStyle=f;q.fillRect((a+1)*2,(b+1)*2,2,2)}}cache[k]=o}
 c.drawImage(o,x,y)}
function oct(c,x,y,w,h,f){c.fillStyle=f;c.fillRect(x+4,y,w-8,h);c.fillRect(x+2,y+2,w-4,h-4);c.fillRect(x,y+4,w,h-8)}
function txt(c,s,x,y,col,al){c.font='14px Ase';c.textBaseline='alphabetic';c.textAlign='left';const w=c.measureText(s).width;c.fillStyle=col;c.fillText(s,Math.round(al==='c'?x-w/2:al==='r'?x-w:x),y);return w}
function wrap(c,s,w){c.font='14px Ase';const o=[];let l='';for(const p of s.split(' ')){if(l&&c.measureText(l+' '+p).width>w){o.push(l);l=p}else l=l?l+' '+p:p}o.push(l);return o}
// the state of a power on a man
function stateOf(m,[id,lv]){const p=POWERS[id];if(m.lv<lv)return'lock';if(p.k==='auto')return m.cd[id]>0?'cool':'auto';if(!heard(m.s))return'deaf';return m.cd[id]>0?'cool':'ready'}
function key(c,x,y,id,st,col,over,press,m){const p=POWERS[id],o=press?2:0,cmd=p.k==='cmd';
 if(cmd&&!press)oct(c,x+3,y+3,36,36,'#0a0d0a');
 if(cmd){const live=st==='ready';oct(c,x+o,y+o,36,36,live?'#fff':over?'#bbb':'#5c625c');oct(c,x+o+2,y+o+2,32,32,live?(over?'#fff23d':col):DARK)}
 else{oct(c,x,y,36,36,over?'#fff':'#3b443b');oct(c,x+2,y+2,32,32,'#141914')}
 icon(c,id,x+o+4,y+o+4,st==='lock'?'#5c625c':st==='deaf'?'#8a8a8a':0);
 if(st==='cool'){const f=Math.min(1,m.cd[id]/p.cd),h=Math.round(16*f)*2;c.fillStyle='#000000b0';c.fillRect(x+2,y+2,32,h)}
 if(st==='lock')c.drawImage((icon(document.createElement('canvas').getContext('2d'),'lock',0,0),cache.ilock),x+18,y+18,22,22)}
// the open card, its corner at 0,0
const PW=264,PH=182;
const slots=m=>JOBS[m.job].p.map((p,i)=>({p,x:9+i*84,y:88,w:36,h:36}));
const promo={x:56,y:51,w:196,h:22};
function card(c,m,hot,press){const col=tintOf(m.s),J=JOBS[m.job];
 oct(c,3,3,PW,PH,'#0a0d0ab0');oct(c,0,0,PW,PH,col);oct(c,4,4,40,71,'#000');oct(c,48,4,PW-52,71,'#000');oct(c,4,79,PW-8,PH-83,'#000');
 c.drawImage(sp.FACES,m.at[1]*80,m.at[0]*71,40,71,4,4,40,71);
 c.fillStyle=col;for(const[a,b]of[[4,4],[42,4],[4,73],[42,73]])c.fillRect(a,b,2,2);
 txt(c,m.name,56,21,'#fff');
 c.drawImage(sp.UNIT_SYMBOLS,J.c*32,0,32,32,52,20,32,32);txt(c,J.n,84,43,col);
 for(let i=0;i<3;i++){const x=PW-46+i*12;if(i<m.lv)c.drawImage(sp.PIP,x,34);else{c.fillStyle='#3b443b';c.fillRect(x+2,36,4,4)}}
 if(m.ready){const on=hot==='promo';oct(c,promo.x,promo.y,promo.w,promo.h,on?'#fff':'#ffd36a');txt(c,'Scegli la specialità',promo.x+promo.w/2,promo.y+16,'#2a1a10','c')}
 else{const b=(y,f,cl,l)=>{txt(c,l,56,y+8,'#8a8a8a');c.fillStyle='#262626';c.fillRect(112,y,136,8);c.fillStyle=cl;c.fillRect(112,y,Math.round(68*f)*2,8)};
  b(50,m.hp,m.hp<.25?'#ff2424':m.hp<.75?'#ff7a14':'#4dff3d','Salute');b(62,m.xp,'#fff23d',m.lv>2?'Élite':'Esp.')}
 const L=slots(m);
 L.forEach((s,i)=>{const st=stateOf(m,s.p);key(c,s.x,s.y,s.p[0],st,col,hot===i,press===i,m);
  const t={lock:['Liv.'+s.p[1],'#8a8a8a'],auto:['Auto','#8a8a8a'],ready:['Usa','#fff'],deaf:['No','#ff7a14'],cool:[Math.ceil(m.cd[s.p[0]]||0)+' s','#ff7a14']}[st];txt(c,t[0],s.x+42,s.y+22,t[1])});
 const i=typeof hot==='number'?hot:0,q=L[i],st=stateOf(m,q.p),P=POWERS[q.p[0]];
 txt(c,P.n,10,142,'#fff');
 const d=st==='lock'?'Si apre al livello '+q.p[1]+'. '+P.d:st==='deaf'?'Fuori dalla portata radio del carro.':P.d;
 wrap(c,d,PW-20).slice(0,2).forEach((l,n)=>txt(c,l,10,157+n*14,'#b9c2b9'))}
const popAt=m=>[142+272*m.s-2,CY-PH-1];
const inR=(x,y,a,b,w,h)=>x>=a&&y>=b&&x<a+w&&y<b+h;
function cardUnder(x,y){for(const q of men)for(const m of q)if(inR(x,y,cardX(m.s,m.j)-8,CY,56,82))return m;return null}
function inPop(x,y){if(!S.open)return false;const[a,b]=popAt(S.open);return inR(x,y,a-4,b-4,PW+8,PH+6)}
function hotOf(x,y){const m=S.open;if(!m)return null;const[a,b]=popAt(m);if(m.ready&&inR(x-a,y-b,promo.x,promo.y,promo.w,promo.h))return'promo';for(const[i,s]of slots(m).entries())if(inR(x-a,y-b,s.x,s.y,80,36))return i;return null}
// the menu of the right button: the squad's own specials
function rows(){const o=[];for(const m of men[S.sel])for(const p of JOBS[m.job].p)if(POWERS[p[0]].k==='cmd')o.push({m,p,st:stateOf(m,p)});return o}
function use(m,id){const p=POWERS[id];S.sel=m.s;
 if(p.aim){S.aim={m,id};S.radio=[m.name+':',`${p.n}: indica ${p.aim}. Tasto destro annulla.`]}
 else{m.cd[id]=p.cd;S.radio=[m.name+':',p.n+', subito!']}S.open=null;S.menu=null}
function draw(t){g.imageSmoothingEnabled=false;g.drawImage(sp.SFONDO,0,0);
 for(const k of S.marks){const a=Math.max(0,1-(t-k.t)/2600);if(!a)continue;g.globalAlpha=Math.min(1,a*2);g.strokeStyle=k.c;g.lineWidth=4;g.beginPath();g.ellipse(k.x,k.y,26,14,0,0,7);g.stroke();if(k.id)icon(g,k.id,k.x-14,k.y-44);g.globalAlpha=1}
 g.fillStyle='#5f574a';g.fillRect(450,20,556,42);const w=txt(g,S.radio[0],462,45,'#ff8a6a');txt(g,S.radio[1],462+w+7,45,'#fff');
 for(let s=0;s<4;s++){const dx=272*s,c=tintOf(s),q=men[s];
  const nm=(n,x)=>g.drawImage(tinted(n+'_FRAME',c),x+dx,572);
  for(const[n,x]of[['SQ_NAME',142],['SQ_GAIT_1',246],['SQ_ROE_0',286],['SQ_FOLLOW_0',326],['SQ_MOUNT_0',366]]){g.drawImage(sp[n],x+dx,572+(n==='SQ_NAME'?0:0));nm(n,x)}
  if(S.sel===s){oct(g,144+dx,574,98,34,c)}txt(g,'Squadra '+(s+1),149+dx,596,S.sel===s?'#000':'#fff');
  for(let j=0;j<4;j++){const x=cardX(s,j),m=q[j];if(!m)continue;const on=S.open===m;
   g.drawImage(sp.HEALTH_BAR,x-8,CY);const h=Math.round(78*m.hp);g.fillStyle=m.hp<.25?'#ff2424':m.hp<.75?'#ff7a14':'#4dff3d';g.fillRect(x-7,CY+79-h,4,h);
   g.drawImage(tinted('CARD',on?'#ffffff':c),x,CY);g.drawImage(sp.UNIT_SYMBOLS,JOBS[m.job].c*32,0,32,32,x,CY,32,32);
   for(let i=0;i<m.lv;i++)g.drawImage(sp.PIP,x+36,CY+4+7*i);g.drawImage(sp.FACES,m.at[1]*80+40,m.at[0]*71,40,44,x+4,CY+32,40,44);
   if(m.ready&&!on){g.fillStyle='#2a1a10';g.beginPath();g.moveTo(x+38,CY-18);g.lineTo(x+27,CY-5);g.lineTo(x+49,CY-5);g.fill();g.fillStyle='#ffd36a';g.beginPath();g.moveTo(x+38,CY-15);g.lineTo(x+31,CY-7);g.lineTo(x+45,CY-7);g.fill();g.fillRect(x+36,CY-8,4,9)}}}
 const[mx,my]=S.mouse;
 if(S.open){const[a,b]=popAt(S.open);g.save();g.translate(a,b);card(g,S.open,S.intro?0:hotOf(mx,my),S.down);g.restore()}
 if(S.menu){const r=rows(),{x,y}=S.menu;oct(g,x+3,y+3,264,40+r.length*18,'#0a0d0ab0');oct(g,x,y,264,40+r.length*18,'#fff');g.fillStyle='#000';g.fillRect(x+2,y+24,260,14+r.length*18);g.fillStyle=tintOf(S.sel);g.fillRect(x+2,y+2,260,20);txt(g,'SQUADRA '+(S.sel+1),x+12,y+17,'#fff');
  r.forEach((o,i)=>{const yy=y+30+i*18,on=inR(mx,my,x+2,yy,260,18);if(on){g.fillStyle=tintOf(S.sel);g.fillRect(x+6,yy,252,18)}const lk=o.st!=='ready';txt(g,(i+1)+'  '+(o.st==='lock'?'Liv.'+o.p[1]+' · ':'')+POWERS[o.p[0]].n+(o.st==='cool'?` (${Math.ceil(o.m.cd[o.p[0]])} s)`:''),x+14,yy+13,lk?'#8a8a8a':'#fff')})}
 if(mx>0&&!S.touch){const f=S.aim&&!cardUnder(mx,my)?'Cursor_Attack':S.open&&hotOf(mx,my)!==null||cardUnder(mx,my)?'Cursor_Select':'Cursor_Idle';g.drawImage(sp[f],mx,my)}}
const near=document.getElementById('vicino'),n2=near.getContext('2d');let shown=men[0][0];
function closeUp(){if(S.open)shown=S.open;n2.clearRect(0,0,near.width,near.height);n2.imageSmoothingEnabled=false;n2.save();n2.translate(1,1);card(n2,shown,S.open&&!S.intro?hotOf(...S.mouse):0,S.down);n2.restore()}
let last=0;
function tick(t){const dt=Math.min(.1,(t-last)/1000);last=t;for(const q of men)for(const m of q)for(const k in m.cd)m.cd[k]=Math.max(0,m.cd[k]-dt);
 if(!S.intro&&!S.touch){const[x,y]=S.mouse,u=S.aim||S.menu?null:cardUnder(x,y);
  if(u&&u!==S.open){if(S.rest!==u){S.rest=u;S.restT=t}else if(t-S.restT>(S.open?120:300)){S.open=u;S.leave=0}}else S.rest=null;
  if(S.open&&!u&&!inPop(x,y)){S.leave=S.leave||t;if(t-S.leave>250){S.open=null;S.leave=0}}else S.leave=0}
 draw(t);closeUp();requestAnimationFrame(tick)}
const pos=e=>{const r=cv.getBoundingClientRect();return[Math.round((e.clientX-r.left)*W/r.width),Math.round((e.clientY-r.top)*H/r.height)]};
const count=()=>{document.getElementById('dati').textContent=S.orders;document.getElementById('fermati').textContent=S.stopped};
cv.addEventListener('pointermove',e=>{S.mouse=pos(e);S.touch=e.pointerType==='touch';S.intro=false});
cv.addEventListener('pointerleave',()=>{if(!S.touch)S.mouse=[-99,-99]});
cv.addEventListener('contextmenu',e=>e.preventDefault());
cv.addEventListener('pointerdown',e=>{S.mouse=pos(e);S.touch=e.pointerType==='touch';S.intro=false;const[x,y]=S.mouse,h=hotOf(x,y),u=cardUnder(x,y);
 if(S.menu){const o=rows().find((_,i)=>inR(x,y,S.menu.x+2,S.menu.y+30+i*18,260,18));if(o&&o.st==='ready')use(o.m,o.p[0]);else if(!o)S.menu=null;return}
 if(e.button===2){if(S.aim){S.radio=[S.aim.m.name+':','ordine annullato.'];S.aim=null}else if(S.open&&inPop(x,y)){S.stopped++;count()}else if(!u&&y<560)S.menu={x:Math.min(x,W-270),y:Math.min(y,430)};return}
 if(S.open&&inPop(x,y)&&!u){const m=S.open;if(h==='promo'){S.radio=[m.name+':','qui si apre la scelta della specialità.'];return}
  if(typeof h==='number'){const p=JOBS[m.job].p[h];if(stateOf(m,p)==='ready'){S.down=h;setTimeout(()=>{S.down=null;use(m,p[0])},110);return}}S.stopped++;count();return}
 if(u){S.sel=u.s;if(S.touch)S.open=S.open===u?null:u;return}
 if(S.touch&&S.open){S.open=null;return}
 if(y>565)return;
 if(S.aim){const{m,id}=S.aim,p=POWERS[id];S.marks.push({x,y,t:performance.now(),c:'#fff23d',id});if(p.cd)m.cd[id]=p.cd;S.radio=[m.name+':',p.n+', ricevuto.'];S.aim=null}
 else{S.marks.push({x,y,t:performance.now(),c:SQC[S.sel]});S.radio=['Squadra '+(S.sel+1)+':','ci muoviamo.']}
 S.orders++;count()});
function names(){used.clear();for(const q of men)for(const m of q)m.name=name(m.sex);list()}
function list(){const l=document.getElementById('nomi');l.replaceChildren(...men.flat().map(m=>{const d=document.createElement('li'),c=document.createElement('canvas'),b=document.createElement('b');c.width=40;c.height=44;c.getContext('2d').drawImage(sp.FACES,m.at[1]*80+40,m.at[0]*71,40,44,0,0,40,44);b.textContent=m.name;d.append(c,b);return d}))}
document.getElementById('altri').addEventListener('click',names);
function shot(w,h,f){const c=document.createElement('canvas');c.width=w;c.height=h;f(c.getContext('2d'));return c}
function sheet(){const el=document.getElementById('tasti');for(const[k,J]of Object.entries(JOBS)){const s=document.createElement('section'),h=document.createElement('h3');h.append(shot(20,20,c=>c.drawImage(sp.UNIT_SYMBOLS,J.c*32+6,6,20,20,0,0,20,20)),J.n);s.append(h);
  for(const[id,lv]of J.p){const r=document.createElement('p'),b=document.createElement('b'),i=document.createElement('span');r.append(shot(40,40,c=>key(c,0,0,id,POWERS[id].k==='auto'?'auto':'ready',SQC[0],0,0,{cd:{}})));b.textContent=POWERS[id].n;i.textContent=(lv?'Livello '+lv:'Dall’inizio')+(POWERS[id].k==='auto'?', automatico':', da premere');const v=document.createElement('span');v.append(b,i);r.append(v);s.append(r)}el.append(s)}
 const ST=[['Pronto','satchel','ready',0,0],['Sotto il mouse','satchel','ready',1,0],['Premuto','satchel','ready',1,1],['In attesa','rpg','cool',0,0],['Non ancora aperto','mines','lock',0,0],['Fuori radio','satchel','deaf',0,0],['Automatico','binoculars','auto',0,0]];
 document.getElementById('stati').append(...ST.map(([n,id,st,o,p])=>{const f=document.createElement('li');f.append(shot(42,42,c=>key(c,0,0,id,st,SQC[0],o,p,{cd:{rpg:12}})),n);return f}))}
(async()=>{await Promise.all([document.fonts.load('14px Ase'),...Object.entries(IMG).map(([k,v])=>new Promise((r,x)=>{const i=new Image;i.onload=()=>{sp[k]=i;r()};i.onerror=x;i.src=v}))]);sheet();list();S.open=men[0][0];cv.parentElement.scrollLeft=0;requestAnimationFrame(tick)})();
