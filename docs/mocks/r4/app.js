// Ortzi mocks · round 4. The Mac app and the phone on one store, and the sheet with every component. A reference, not code to copy.
// A state change never draws a row again: the engine sets data-st (none, work, unread, needs) and data-from on it, and app.css moves the parts.
(()=>{
// An avatar is a sealed picture. The app trims its empty margin and fits it, and nothing else: it cannot read, move or recolour what is in it.
// face.src: the picture. face.box: its visible part [left, top, right, bottom] in parts of 1.
window.FACE=(()=>{
const FIT=.95;
const fit=(f,z)=>{const [l,t,r,b]=f.box,s=z*FIT/Math.max(r-l,b-t);return {x:z/2-(l+r)/2*s,y:z/2-(t+b)/2*s,s}};
const image=(f,z)=>{const {x,y,s}=fit(f,z),n=v=>v.toFixed(2);return `<image href="${f.src}" x="${n(x)}" y="${n(y)}" width="${n(s)}" height="${n(s)}"/>`};
return {image,svg:(f,z)=>`<svg class="art" width="${z}" height="${z}" viewBox="0 0 ${z} ${z}" aria-hidden="true">${image(f,z)}</svg>`}})();
const esc=s=>String(s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const md=s=>esc(s).replace(/`([^`]+)`/g,'<code>$1</code>');
const I=(n,s)=>ICON(n,s);
const LABEL={none:'',unread:'Unread',work:'Working',needs:'Needs you'};
const store={bots:[],sessions:[],bot:'orbit',conv:'orbit',list:true,open:'orbit',chat:null};
const reset=()=>{const d=structuredClone({b:DATA.bots,s:DATA.sessions});Object.assign(store,{bots:d.b,sessions:d.s,bot:'orbit',conv:'s378',open:null,chat:null})};
const bot=id=>store.bots.find(b=>b.id===id), sess=id=>store.sessions.find(s=>s.id===id), conv=id=>bot(id)||sess(id), owner=c=>c.bot?bot(c.bot):c;
const counts=id=>{const n={needs:0,work:0,unread:0};store.sessions.forEach(s=>{if(s.bot===id&&s.st!=='none')n[s.st]++});return n};
const top=n=>n.needs?'needs':n.work?'work':n.unread?'unread':'none';
const words=n=>[n.needs&&`${n.needs} needs you`,n.work&&`${n.work} working`,n.unread&&`${n.unread} unread`].filter(Boolean).join(' · ');

// ---- the parts that carry the look
const D=window.D={
 name:'',idea:'',points:[],motions:[],changes:[],cost:'',
 // The three signs, for places with no face: "…" works, a dot is unread, "!" needs you. Always in the page, so that CSS can move them.
 mark:(st,size=14)=>`<i class="mark" style="--m:${size}px" data-st="${st}" role="img" aria-label="${LABEL[st]}"><svg viewBox="0 0 14 14"><g class="mw"><circle cx="2.6" cy="7" r="1.5"/><circle cx="7" cy="7" r="1.5"/><circle cx="11.4" cy="7" r="1.5"/></g><circle class="mu" cx="7" cy="7" r="4"/><g class="mn"><path d="M5.3 2.7 a1.7 1.7 0 0 1 3.4 0 l-.5 5 a1.2 1.2 0 0 1 -2.4 0 Z"/><circle cx="7" cy="11.7" r="1.6"/></g></svg></i>`,
 // A bot's face. st: the state of its bot chat. o.rail / o.row / o.head / o.small say where it stands. The state is in the corner of the avatar.
 face:(f,size,st='none',o={})=>`<span class="face" style="--fs:${size}px" data-st="${st}">${FACE.svg(f,size)}</span>`,
 // What stands at the end of the second line of a row.
 slot:st=>D.mark(st,14),
 preview:(b,ph)=>esc(b.preview),
 text:(el,html)=>{el.innerHTML=html;el.animate([{opacity:0},{opacity:1}],{duration:200,easing:'ease-out'})},
 before:(el,from,to)=>{},changed:(el,from,to)=>{},
 // What is on in the sessions of a bot, the strongest thing only: how many need him (magenta), else how many are unread (grey), else "…".
 sess:n=>n.needs?`<i class="num" data-k="needs">${n.needs}</i>`:n.unread?`<i class="num" data-k="unread">${n.unread}</i>`:n.work?`<i class="num" data-k="work"><b></b><b></b><b></b></i>`:'',
 working:(size=14)=>D.mark('work',size),
 // The sign of the status line in a chat. c: the bot.
 doing:c=>D.mark('work',14),
 logo:size=>`<span class="logo" style="font-size:${size}px">Ortzi</span>`,
 appicon:size=>`<span class="appicon" style="--ai:${size}px"></span>`,
 extraSheet:()=>''
};
const RSS=id=>`<span class="rsess" data-rsess="${id}">${D.sess(counts(id))}</span>`;

// ---- rows
const railBot=b=>`<button class="rb" data-conv="${b.id}" data-st="${b.st}" data-bot="${b.id}" data-on="${store.bot===b.id}" title="${b.name}">${D.face(b.face,40,b.st,{rail:1})}<span class="rslot">${D.slot(b.st)}</span>${RSS(b.id)}</button>`;
const botRow=(b,ph)=>`<div class="brw" data-key="${b.id}"><button class="brow" data-conv="${b.id}" data-st="${b.st}" data-bot="${b.id}" data-on="${!ph&&store.bot===b.id}">${D.face(b.face,ph?44:36,b.st,{row:1,ph})}<span class="bt"><span class="b1"><b class="cut">${b.name}</b>${ph?'':RSS(b.id)}<time data-f="time">${b.time}</time></span><span class="b2"><span class="bp" data-f="preview">${D.preview(b,ph)}</span>${D.slot(b.st)}</span></span></button>${ph&&store.sessions.some(s=>s.bot===b.id)?`<button class="fold" data-fold="${b.id}" aria-expanded="${store.open===b.id}" aria-label="Sessions of ${b.name}"><i>${I('chevron-down',18)}</i>${RSS(b.id)}</button>`:''}</div>`;
const title=t=>{const m=t.match(/^([A-Z]+-\d+) · (.*)/);return m?`<em>${m[1]}</em> ${esc(m[2])}`:esc(t)};
const sessRow=(s,ph)=>`<button class="srow" data-conv="${s.id}" data-st="${s.st}" data-on="${!ph&&store.conv===s.id}"><span class="st cut">${title(s.title)}</span>${ph?'':`<time data-f="time">${s.time}</time>`}${D.mark(s.st,14)}</button>`;
const needRow=c=>{const a=DATA.asks[c.id],o=owner(c);return `<div class="nwrap" data-need="${c.id}"><button class="nrow" data-conv="${c.id}" data-st="needs">${D.face(o.face,30,'needs',{small:1})}<span class="nx"><b>${esc(a.title)}</b><small>${esc(a.place)} · ${a.wait}</small></span></button></div>`};
const needs=()=>[...store.bots,...store.sessions].filter(c=>c.st==='needs');
const groups=(id,ph)=>{const m=new Map();store.sessions.filter(s=>s.bot===id&&(!ph||s.st!=='none'||/h|min|now/.test(s.time))).forEach(s=>m.set(s.project,[...(m.get(s.project)||[]),s]));return [...m]};

// ---- chat
const bubble=x=>x.day?`<div class="day">${x.day}</div>`:x.sep?`<div class="sep"><span>${x.sep}</span></div>`:x.who==='bot'?`<div class="m bot"><p>${md(x.t)}</p>${x.ul?`<ul>${x.ul.map(l=>`<li>${md(l)}</li>`).join('')}</ul>`:''}${x.code?`<pre>${esc(x.code)}</pre>`:''}</div>`:`<div class="m me ${x.who}">${x.who==='steer'?`<span class="smark">${I('corner-down-right',13)}Steer</span>`:''}<p>${md(x.t)}</p></div>`;
const status=(t,el='11m 03s',c)=>`<div class="status">${D.doing(c||DATA.bots[0])}<span class="stx">${esc(t)}</span><time>${el}</time></div>`;
const btn=(k,t,ic)=>`<button class="btn ${k}">${ic?I(ic,15):''}${t}</button>`;
const ask=id=>{const a=DATA.asks[id];return `<div class="ask" data-ask="${id}"><div class="ask-h"><b>${esc(a.title)}</b>${D.mark('needs',14)}</div>${a.cmd?`<div class="paper"><pre>${esc(a.cmd)}</pre><small>${esc(a.why)}</small></div><div class="acts"><button class="btn first" data-answer="${id}">Allow once</button><button class="btn second" data-answer="${id}">Always in this session</button><i class="grow"></i><button class="btn quiet deny" data-answer="${id}">Deny</button></div>`:`<div class="paper list">${a.choices.map(c=>`<button data-answer="${id}">${esc(c)}${I('chevron-right',15)}</button>`).join('')}</div>`}</div>`};
const composer=(name,st,ph)=>{const w=st==='work',z=ph?20:17;return `<div class="composer" data-st="${st}"><div class="field">${w?`Steer ${name} while it works`:`Message ${name}`}</div><div class="crow"><button class="ib plus" aria-label="Attach">${I('plus',z)}</button><button class="chip">Opus 5.6${I('chevron-down',12)}</button><button class="chip">High${I('chevron-down',12)}</button><i class="grow"></i>${w&&!ph?`<button class="chip">Queue</button>`:''}${ph?'':`<button class="ib">${I('mic',z)}</button>`}<button class="send" data-st="${st}" aria-label="${w?'Stop':ph?'Record':'Send'}"><span>${w?'<i class="stop"></i>':I(ph?'mic':'arrow-up',z)}</span></button></div></div>`};
const chat=(id,ph)=>{const c=conv(id),o=owner(c),n=o.name;return `<div class="chat" data-conv="${id}" data-st="${c.st}"><header>${ph?`<button class="ib" data-back>${I('arrow-left',22)}</button>`:''}${D.face(o.face,ph?30:24,'unread',{head:1})}<span class="ht"><b class="cut">${esc((c.title||n).replace(/^[A-Z]+-\d+ · /,''))}</b><small>${c.bot?`${n} › ${c.project}`:'Bot chat'}</small></span><i class="grow"></i>${c.st==='work'?`<button class="tasks">2${ph?'':' tasks'}</button>`:''}${ph?`<button class="ib">${I('plus',22)}</button>`:`<button class="ib">${I('panel-left',17)}</button>`}</header><div class="scroll"><div class="col">${(DATA.chats[id]||[{day:'Today'},{who:'bot',t:c.preview||'No messages yet.'}]).map(bubble).join('')}${(c.extra||[]).map(bubble).join('')}${c.st==='work'?status(DATA.doing[id]||'Thinking','11m 03s',o):''}</div></div><div class="dock">${c.st==='needs'?ask(id):''}${composer(n,c.st,ph)}</div></div>`};

// ---- shells
const $=(s,r=document)=>r.querySelector(s), $$=(s,r=document)=>[...r.querySelectorAll(s)];
const sessCol=()=>{const b=bot(store.bot);return `<div class="c2h"><b>${b.name}</b><button class="ib">${I('plus',17)}</button></div><button class="srow bcrow" data-conv="${b.id}" data-st="${b.st}" data-on="${store.conv===b.id}"><span class="st">Bot chat</span><time data-f="time">${b.time}</time>${D.mark(b.st,14)}</button><div class="c2l">${groups(b.id).map(([p,l])=>`<div class="gh"><b>${p}</b></div>${l.map(s=>sessRow(s)).join('')}`).join('')}</div>`};
const nsec=()=>`<section class="needs" data-n="${needs().length}"><h4>Needs you</h4><div class="nlist">${needs().map(needRow).join('')}</div></section>`;
const phHome=()=>`<header>${D.logo(22)}<i class="grow"></i><button class="ib">${I('search',22)}</button><button class="ib">${I('plus',22)}</button></header><div class="scroll">${nsec()}<section><h4>Bots</h4><div class="bots">${store.bots.map(b=>`<div class="bgroup" data-flip="${b.id}" data-open="${store.open===b.id}">${botRow(b,1)}<div class="tree" data-open="${store.open===b.id}"><div>${groups(b.id,1).map(([p,l])=>`<div class="gh"><b>${p}</b></div>${l.map(s=>sessRow(s,1)).join('')}`).join('')}<button class="srow all"><span class="st">See all</span>${I('chevron-right',18)}</button></div></div></div>`).join('')}</div></section></div>`;
const column=()=>`<div class="c1t"><i class="tl"><b></b><b></b><b></b></i><i class="grow"></i><button class="ib" data-listmode aria-label="Faces or list">${I('panel-left',17)}</button><button class="ib">${I('plus',17)}</button></div><button class="find">${I('search',15)}<span>Search</span></button><button class="nbtn" data-n="${needs().length}"><span class="nl">Needs you</span><span class="nc">${D.mark('needs',14)}<b data-ncount>${needs().length}</b></span></button><div class="bots">${store.bots.map(b=>`<div data-flip="${b.id}">${store.list?botRow(b):railBot(b)}</div>`).join('')}</div>`;
function renderMac(){const m=$('.mac');m.dataset.list=store.list;m.innerHTML=`<aside class="c1">${column()}</aside><aside class="c2">${sessCol()}</aside><main>${chat(store.conv)}</main>`}
function renderPhone(){$('.phone').innerHTML=`<div class="home">${phHome()}</div><div class="over" data-open="false"></div>`}
const renderChat=()=>{$('.mac main').innerHTML=chat(store.conv);const e=$('.mac main .scroll');e.scrollTop=1e6};
function renderAll(){renderMac();renderPhone();const e=$('.mac main .scroll');e.scrollTop=1e6}

// ---- engine
function flip(list,work){const kids=$$(':scope>[data-flip]',list),was=new Map(kids.map(k=>[k.dataset.flip,k.getBoundingClientRect().top]));work();const z=list.getBoundingClientRect().width/list.offsetWidth||1;$$(':scope>[data-flip]',list).forEach(k=>{const d=(was.get(k.dataset.flip)-k.getBoundingClientRect().top)/z;if(Math.abs(d)>1)k.animate([{transform:`translateY(${d}px)`},{transform:'none'}],{duration:D.flipMs||320,easing:D.flipEase||'cubic-bezier(.22,1,.36,1)'})})}
function set(id,o){
 const c=conv(id),from=c.st;Object.assign(c,o);const to=c.st,b=owner(c),n=counts(b.id);
 $$(`[data-conv="${id}"]`).forEach(el=>{
  if(el.classList.contains('chat'))return;
  D.before(el,from,to);
  el.dataset.from=from;el.dataset.st=to;
  $$('.face[data-st]',el).forEach(f=>{if(!el.classList.contains('nrow'))f.dataset.st=to});
  $$('.mark,[data-s]',el).forEach(m=>{m.dataset.from=from;m.dataset.st=to;m.setAttribute('aria-label',LABEL[to])});
  const p=$('[data-f=preview]',el);if(p&&o.preview!==undefined)D.text(p,D.preview(c));else if(p&&from!==to&&D.previewByState)D.text(p,D.preview(c));
  const q=$('[data-f=plain]',el);if(q&&o.preview!==undefined)q.textContent=c.preview;
  $$('[data-f=time]',el).forEach(t=>{t.textContent=c.time});
  D.changed(el,from,to);
 });
 $$(`[data-rsess="${b.id}"]`).forEach(e=>{const h=D.sess(n);if(e.innerHTML!==h){e.innerHTML=h;e.firstChild&&e.firstChild.animate([{scale:.6,opacity:0},{scale:1,opacity:1}],{duration:200,easing:'cubic-bezier(.22,1,.36,1)'})}});
 if(store.conv===id&&from!==to)renderChat();
 if(store.chat===id&&from!==to)$('.over').innerHTML=chat(id,1);
 // Needs you
 const k=needs().length;$$('[data-n]').forEach(e=>e.dataset.n=k);$$('[data-ncount]').forEach(e=>e.textContent=k||e.textContent);
 $$('.nlist').forEach(l=>{const e=$(`[data-need="${id}"]:not(.out)`,l);if(to==='needs'&&!e){l.insertAdjacentHTML('beforeend',needRow(c));$$('.nwrap',l).at(-1).classList.add('in')}else if(to!=='needs'&&e){e.classList.add('out');setTimeout(()=>e.remove(),420)}});
}
function rise(id){const i=store.bots.findIndex(b=>b.id===id);if(i<=0)return;const [b]=store.bots.splice(i,1);store.bots.unshift(b);$$('.app .bots').forEach(l=>flip(l,()=>l.prepend($(`:scope>[data-flip="${id}"]`,l))))}
function openConv(id){const c=conv(id);store.conv=id;const nb=owner(c).id,moved=nb!==store.bot;store.bot=nb;if(moved)$('.mac .c2').innerHTML=sessCol();$$('.mac .c2 .srow').forEach(r=>r.dataset.on=r.dataset.conv===id);$$('.mac .c1 [data-bot]').forEach(r=>r.dataset.on=r.dataset.bot===nb);renderChat();if(c.st==='unread')setTimeout(()=>set(id,{st:'none'}),350)}
const SCENES={
 start:()=>set('civic',{st:'work',time:'now',preview:'Sum up the minutes of the last meeting.'}),
 reply:()=>{set('civic',{st:'unread',time:'now',preview:'Done. Three votes, one of them needs your signature.'});rise('civic')},
 need:()=>{set('ledger',{st:'needs',time:'now',preview:DATA.asks.ledger.title});rise('ledger')},
 answer:()=>{set('juno',{st:'work',time:'now',preview:'Tue 5 Jan, 09:20'})},
 finish:()=>{set('juno',{st:'unread',time:'now',preview:'Booked. Tuesday 5 January at 09:20.'});rise('juno');set('saudit',{st:'unread',time:'now'})},
 read:()=>{['civic','juno','orbit','s378','sstack'].forEach((id,i)=>setTimeout(()=>conv(id).st==='unread'&&set(id,{st:'none'}),i*90))}
};
const SCENE_NAMES={start:'Civic starts to work',reply:'Civic answers',need:'Ledger needs you',answer:'You answer Juno',finish:'Two turns end',read:'You read them all'};
let timer=[];const stop=()=>{timer.forEach(clearTimeout);timer=[];$('[data-play]').textContent='Play all'};
const playAll=()=>{if(timer.length)return stop();store.list;reset();renderAll();$('[data-play]').textContent='Stop';Object.keys(SCENES).forEach((k,i)=>timer.push(setTimeout(()=>{SCENES[k]();hi(k)},900+i*2100)));timer.push(setTimeout(stop,900+6*2100))};
const hi=k=>$$('[data-scene]').forEach(b=>b.dataset.on=b.dataset.scene===k);

// ---- component sheet
const FO=()=>[DATA.bots[0],DATA.bots[1],DATA.bots[2],DATA.bots[3],DATA.bots[4],DATA.bots[5],DATA.bots[6],DATA.bots[7]];
const card=(t,h,c='')=>`<section class="sec ${c}"><h3>${t}</h3>${h}</section>`;
const STS=['none','work','unread','needs'];
function sheet(){
 const row=(st,p)=>botRow({...DATA.bots[0],id:'x-'+st,st,preview:p,time:st==='work'?'now':'12 min'}).replace('data-on="true"','data-on="false"');
 return `<div class="sheet"><section class="sec lead"><h2>${D.name}</h2><p class="idea">${D.idea}</p><ul>${D.points.map(p=>`<li>${p}</li>`).join('')}</ul></section>
 ${card('One bot, four states',`<div class="cyc">${['none','work','unread','needs'].map((s,i)=>row(s,['The summary is in the folder.',"Check last night's backup.",'Both research reports are in.','Which slot do I book?'][i])).join('')}</div><div class="demo-one"><div class="one">${botRow({...DATA.bots[3],id:'demo',face:DATA.bots[3].face})}</div><div class="btns">${STS.map(s=>`<button class="btn second" data-demo="${s}">${LABEL[s]||'Idle'}</button>`).join('')}</div></div>`,'wide')}
 ${card('Every kind of face, every state',`<div class="fgrid">${STS.map(s=>`<span class="fl">${LABEL[s]||'Idle'}</span>${FO().map(b=>D.face(b.face,48,s,{sheet:1})).join('')}`).join('')}</div><p class="note">Every avatar is a sealed picture. Orbit, Civic and Tinker are soft faces from Hermes, Juno and Mirren its flat ones, the others are uploads.</p>`,'wide')}
 ${card('By size',`<div class="szs">${[72,48,44,40,36].map(z=>`<div><span class="fl">${z}</span>${STS.map(s=>D.face(DATA.bots[0].face,z,s,{sheet:1,small:z<34})).join('')}</div>`).join('')}</div>`)}
 ${card('Where there is no face',`<div class="mgrid">${[14,20,28].map(z=>`<span class="fl">${z}</span>${STS.slice(1).map(s=>D.mark(s,z)).join('')}`).join('')}</div>`)}
 ${card('Sessions of a bot',`<div class="wrap">${[{needs:0,work:0,unread:2},{needs:1,work:1,unread:2},{needs:0,work:2,unread:0}].map(D.sess).join('')}</div><p class="note">A number is always sessions. With a magenta ring: how many need you. Grey: how many are unread. Three dots: they only work.</p>`)}
 ${card('Session rows',`<div class="srows">${['s377','s378','sstack','s366'].map(id=>sessRow({...DATA.sessions.find(s=>s.id===id),id:'y'+id})).join('')}</div>`)}
 ${card('Buttons',`<div class="wrap">${btn('first','Allow once')}${btn('second','Always in this session')}${btn('quiet','Cancel')}${btn('quiet deny','Deny')}${btn('second','New session','plus')}<button class="btn first" disabled>Send</button></div><div class="wrap"><button class="ib">${I('search',18)}</button><button class="ib">${I('plus',18)}</button><button class="ib" data-on="true">${I('panel-left',18)}</button><button class="chip">Opus 5.6${I('chevron-down',12)}</button><button class="chip" data-on="true">High${I('chevron-down',12)}</button><kbd>⌘K</kbd><kbd>E</kbd></div>`)}
 ${card('Request',`${ask('s377')}<div class="receipt">Allowed once · 23:41</div>`)}
 ${card('Composer',`${composer('Orbit','none')}<div style="height:12px"></div>${composer('Orbit','work')}`)}
 ${card('Status line',`${status('Running the server tests','11m 03s',DATA.bots[0])}${status('Reading the backup log','2m 14s',DATA.bots[5])}`)}
 ${card('Menu and toast',`<div class="menu"><button>${I('pin',15)}Pin to top</button><button data-on="true">${I('pencil',15)}Rename</button><button>${I('archive',15)}Archive</button></div><div class="toast"><span>Archived</span><b class="cut">Disk usage report</b><button>Undo</button></div>`)}
 ${card('Name and icon',`<div class="wrap brand">${D.appicon(72)}${D.appicon(40)}${D.logo(40)}${D.logo(22)}${D.logo(13)}</div>`)}
 ${card('Colour',`<div class="sw">${[['--bg','Surface'],['--side','Sidebar'],['--sunk2','Pressed'],['--line','Hairline'],['--ink4','Ink 4'],['--ink3','Ink 3'],['--ink2','Ink 2'],['--ink','Ink'],['--att','Needs you'],['--bad','Error']].map(([v,n])=>`<span><i style="background:var(${v})"></i>${n}</span>`).join('')}</div>`)}
 ${card('Type',`<div class="ty"><p style="font-size:22px;font-weight:650">Title 22</p><p style="font-size:16.5px;font-weight:560">Bot name 16.5</p><p style="font-size:15px;font-variation-settings:'ROND' 100">Message text 15, round</p><p style="font-size:13px;color:var(--ink2)">Row text 13</p><p style="font-size:12px;color:var(--ink3)">Time and place 12</p></div>`)}
 ${D.extraSheet()}
 ${D.motions.length?card('Motion',`<table><tr><th>When</th><th>What moves</th><th>Time</th></tr>${D.motions.map(m=>`<tr><td>${m[0]}</td><td>${m[1]}</td><td>${m[2]}</td></tr>`).join('')}</table>`,'wide'):''}
 ${D.changes.length?card('What it changes in the design rules',`<ul>${D.changes.map(c=>`<li>${c}</li>`).join('')}</ul>${D.cost?`<p class="note">${D.cost}</p>`:''}`,'wide'):''}</div>`;
}

// ---- page
function boot(){
 reset();const q=new URLSearchParams(location.search),h=location.hash.slice(1);
 document.body.innerHTML=`<nav class="bar"><b>Ortzi · round 4</b><div class="seg"><button data-tab="app">In the app</button><button data-tab="sheet">The system</button></div><i class="grow"></i><label><input type="checkbox" data-slow> Slow</label><label><input type="checkbox" data-still> Reduced motion</label></nav>
 <div class="tab app"><div class="scenes"><button class="btn first" data-play>Play all</button>${Object.entries(SCENE_NAMES).map(([k,n],i)=>`<button class="btn second" data-scene="${k}">${n}</button>`).join('')}<button class="btn quiet" data-reset>Reset</button></div><div class="stage"><div class="fit fm"><div class="mac"></div></div><div class="fit fp"><div class="phone"></div></div></div></div><div class="tab sys" hidden>${sheet()}</div>`;
 store.list=!h.includes('rail');renderAll();
 const tab=t=>{$('.tab.app').hidden=t!=='app';$('.tab.sys').hidden=t==='app';$$('[data-tab]').forEach(b=>b.dataset.on=b.dataset.tab===t);fit()};
 const fit=()=>{const W=innerWidth,wide=W>=860,pad=wide?24:12;const m=$('.fm'),p=$('.fp');const pw=390,ph=780,mw=1180,mh=780;let k=wide?Math.min(1,(W-pad*2-20)/(mw+pw)):Math.min(1,(W-pad*2)/mw),kp=wide?k:Math.min(1,(W-pad*2)/pw);[[m,k,mw,mh],[p,kp,pw,ph]].forEach(([e,z,w,hh])=>{e.style.width=w*z+'px';e.style.height=hh*z+'px';e.firstElementChild.style.cssText=`width:${w}px;height:${hh}px;transform:scale(${z});transform-origin:0 0`})};
 addEventListener('resize',fit);tab(h.includes('sys')?'sheet':'app');
 const slow=e=>{if($('[data-slow]').checked)document.getAnimations().forEach(a=>a.playbackRate=.25)};
 ['transitionrun','animationstart'].forEach(e=>document.addEventListener(e,slow));
 document.addEventListener('change',e=>{if(e.target.matches('[data-still]'))document.documentElement.classList.toggle('still',e.target.checked)});
 document.addEventListener('click',e=>{const t=s=>e.target.closest(s);let x;
  if(x=t('[data-tab]'))return tab(x.dataset.tab);
  if(t('[data-play]'))return playAll();
  if(t('[data-reset]')){stop();reset();renderAll();hi();return}
  if(x=t('[data-scene]')){stop();SCENES[x.dataset.scene]();return hi(x.dataset.scene)}
  if(x=t('[data-demo]')){const s=x.dataset.demo,el=$('.one .brow'),from=el.dataset.st,b={...DATA.bots[3],id:'demo',st:s,preview:{none:'The summary is in the folder.',work:'Sum up the minutes of the last meeting.',unread:'Done. Three votes, one needs your signature.',needs:'Do I send it to everyone?'}[s]};D.before(el,from,s);el.dataset.from=from;el.dataset.st=s;$$('.face,.mark,[data-s]',el).forEach(m=>{m.dataset.from=from;m.dataset.st=s});D.text($('[data-f=preview]',el),D.preview(b));return D.changed(el,from,s)}
  if(t('.sheet'))return;
  if(t('[data-listmode]')){store.list=!store.list;$('.mac').dataset.list=store.list;$('.mac .c1').innerHTML=column();return}
  if(x=t('[data-fold]')){const id=x.dataset.fold,o=store.open===id;store.open=o?null:id;$$('.phone [data-fold]').forEach(f=>f.setAttribute('aria-expanded',f.dataset.fold===store.open));$$('.phone .bgroup').forEach(g=>{g.dataset.open=$('.tree',g).dataset.open=g.dataset.flip===store.open});return}
  if(x=t('[data-answer]')){const id=x.dataset.answer,c=conv(id);c.extra=[...(c.extra||[]),{who:'me',t:x.textContent}];return set(id,{st:'work',time:'now',...(c.bot?{}:{preview:x.textContent})})}
  if(t('[data-back]')){store.chat=null;$('.over').dataset.open=false;return}
  if((x=t('.phone [data-conv]'))&&!t('.over')){const id=x.dataset.conv;store.chat=id;const o=$('.over');o.innerHTML=chat(id,1);o.dataset.open=true;$('.scroll',o).scrollTop=1e6;if(conv(id).st==='unread')setTimeout(()=>set(id,{st:'none'}),500);return}
  if((x=t('.mac [data-conv]'))&&!t('.chat'))return openConv(x.dataset.conv);
 });
 window.READY=true;
}
addEventListener('DOMContentLoaded',boot);

// ---- the signs: one capsule in a cut at the corner of the avatar
Object.assign(D,{name:'The signs',flipMs:320,
idea:'The avatar is a picture from Hermes and stays as it is. The sign has a place of its own, cut into the corner: "…" while the bot works, a dot when it answered, "!" when it needs you.',
points:['One place for all three states: the lower right corner of the avatar. The end of a row has only the time.','Working: a light capsule with three dots that breathe one after the other. It is the quietest of the three.','Unread: the capsule closes to an ink dot, and the name is bold.','Needs you: it closes to a magenta circle, and its dots become the "!".','Read: the corner closes and the picture is whole again.','The picture is cut, not covered, so the edge is clean on every avatar and every ground.'],
motions:[['A bot starts','The corner opens and the capsule comes out of it','300 ms, then 1.8 s a round'],['The answer comes','The capsule closes to a dot, the name gets bold','300 ms'],['It needs you','The capsule closes to a circle, the dots meet and become "!"','300 ms'],['You answer','The circle opens, the "!" parts into three dots','300 ms'],['You read it','The dot goes back into the corner, the name gets lighter','300 ms'],['A row moves up','The row slides to its new place','320 ms']],
changes:['Ortzi never draws on an avatar, moves it or recolours it. It trims the empty margin round the picture, so that all avatars have one size.','The state of a bot chat is on the corner of the avatar, no longer at the end of the row.','The same three signs stand in a session row and on a request, where there is no avatar.'],
cost:'Mac: the picture in an SVG with a mask. Android: the same rounded rect cleared from the bitmap, then the capsule on a Canvas. Both trim the margin once per picture. No new data from the gateway.'});
// Height, width and dot size by the size of the avatar, in px.
const SZ=z=>z>=60?{h:24,w:39,u:18}:z>=46?{h:17,w:28,u:13}:z>=42?{h:16,w:26,u:12}:z>=38?{h:15,w:24,u:11}:z>=34?{h:14,w:22,u:10}:{h:13,w:20,u:9};
const inner=h=>{const u=h/16;return `<g class="si" style="--u:${u}px"><circle class="d1" r="${1.6*u}"/><circle class="d3" r="${1.6*u}"/><path class="stem" d="M${-1.35*u} ${-3.7*u}a${1.35*u} ${1.35*u} 0 0 1 ${2.7*u} 0L${.85*u} ${.9*u}a${.85*u} ${.85*u} 0 0 1 ${-1.7*u} 0Z"/><circle class="d2" r="${1.6*u}"/></g>`};
let id=0;const GAP=2;
D.face=(f,z,st='none',o={})=>{if(o.head||z<28)return `<span class="face" style="--fs:${z}px">${FACE.svg(f,z)}</span>`;
 const {h,w,u}=SZ(z),n='k'+id++,cx=z+3-h/2,cy=z+2.5-h/2;
 return `<span class="face cutf" style="--fs:${z}px;--h:${h}px;--w:${w}px;--ud:${u}px" data-st="${st}"><svg width="${z}" height="${z}" viewBox="0 0 ${z} ${z}"><mask id="${n}" maskUnits="userSpaceOnUse" x="-8" y="-8" width="${z+16}" height="${z+16}"><rect x="-8" y="-8" width="${z+16}" height="${z+16}" fill="#fff"/><g transform="translate(${cx} ${cy})"><rect class="cp hole" style="--gp:${GAP}px" fill="#000"/></g></mask><g mask="url(#${n})">${FACE.image(f,z)}</g><g transform="translate(${cx} ${cy})"><rect class="cp" style="--gp:0px"/><g class="sx">${inner(h)}</g></g></svg></span>`};
const cap=(st,h=16,w=26)=>`<i class="face cutf solo" style="--fs:${h}px;--h:${h}px;--w:${w}px;--ud:${h*.6}px;width:${st==='work'?w:h}px" data-st="${st}"><svg width="${h}" height="${h}" viewBox="0 0 ${h} ${h}" style="margin-left:${st==='work'?w-h:0}px"><g transform="translate(${h/2} ${h/2})"><rect class="cp" style="--gp:0px"/><g class="sx">${inner(h)}</g></g></svg></i>`;
// Where there is no avatar: the same three signs, at the right edge of their place.
D.mark=(st,z=14)=>{const h=z*.93,w=h*1.6;return `<i class="mark cutf" style="--m:${z}px;--h:${h}px;--w:${w}px;--ud:${h*.66}px" data-st="${st}" role="img" aria-label="${LABEL[st]}"><svg width="${z}" height="${z}" viewBox="0 0 ${z} ${z}"><g transform="translate(${z-h/2} ${z/2})"><rect class="cp" style="--gp:0px"/><g class="sx">${inner(h)}</g></g></svg></i>`};
D.slot=()=>'';
D.doing=()=>cap('work',15,24);
D.appicon=z=>{const n='k'+id++;return `<span class="appicon" style="--ai:${z}px"><svg width="${z}" height="${z}" viewBox="0 0 72 72"><mask id="${n}"><rect width="72" height="72" fill="#fff"/><circle cx="50" cy="50" r="11.5" fill="#000"/></mask><circle cx="35" cy="35" r="20" fill="#fff" mask="url(#${n})"/><circle cx="50" cy="50" r="8" fill="#fff"/></svg></span>`};
D.extraSheet=()=>card('Eight at work at once',`<div class="eight">${FO().map(b=>D.face(b.face,40,'work',{sheet:1})).join('')}</div>`)+card('On its own',`<div class="wrap">${cap('work')}${cap('needs')}</div><p class="note">In the status line of a chat, and on a request.</p>`);

})();
