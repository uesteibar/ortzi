// Sample data, invented. The shape follows the app's real view models: a bot chat has one mark, sessions have counts.
// st: none | unread | work | needs. A bot's own mark is that of its BOT CHAT only. Its sessions never change it.
window.DATA=(()=>{
const av=id=>({src:'data:image/svg+xml,'+encodeURIComponent(AVATARS[id].svg),color:AVATARS[id].color,box:BOX[id]});
const bots=[
 {id:'orbit',name:'Orbit',face:av('orbit'),st:'unread',time:'12 min',preview:'Both reports are in. Every item works without a plugin, except push.'},
 {id:'sentinel',name:'Sentinel',face:av('sentinel'),st:'work',time:'now',preview:"Check last night's backup of the home server."},
 {id:'juno',name:'Juno',face:av('juno'),st:'needs',time:'6 min',preview:'Which slot do I book for the car inspection?'},
 {id:'civic',name:'Civic',face:av('civic'),st:'none',time:'Sat',preview:'The summary is in the folder.'},
 {id:'ledger',name:'Ledger',face:av('ledger'),st:'none',time:'Fri',preview:'Done.'},
 {id:'mirren',name:'Mirren',face:av('mirren'),st:'none',time:'Thu',preview:'Merged. The preview is up.'},
 {id:'vesta',name:'Vesta',face:av('vesta'),st:'none',time:'23 Dec',preview:'Noted for Monday.'},
 {id:'tinker',name:'Tinker',face:av('tinker'),st:'none',time:'21 Dec',preview:'OK.'}
];
const s=(id,bot,project,title,st,time)=>({id,bot,project,title,st:st||'none',time});
const sessions=[
 s('s377','orbit','Meridian','MER-377 · Workspace switch opens the last page','needs','4 min'),
 s('s378','orbit','Meridian','MER-378 · Saved views: server','work','now'),
 s('s366','orbit','Meridian','MER-366 · Saved views: contract','none','2 h'),
 s('s357','orbit','Meridian','MER-357 · Due reminders','none','Yesterday'),
 s('s342','orbit','Meridian','MER-342 · Cloud plan','none','Mon'),
 s('saudit','orbit','Ortzi','Protocol audit','work','now'),
 s('sstack','orbit','Ortzi','UI stack research','unread','25 min'),
 s('sshape','orbit','Ortzi','Shaping','none','1 h'),
 s('spub','orbit','Harbor','Publish the site','none','22 Dec'),
 s('sdocker','sentinel','Devbox','Rootless Docker migration','none','Yesterday'),
 s('sdisk','sentinel','Devbox','Disk usage report','none','Sat'),
 s('sgift','juno','Home','Gift ideas','none','3 h'),
 s('strip','juno','Home','Weekend in Lisbon','none','Sat'),
 s('sq4','ledger','2026','Q4 summary','none','Fri')
];
const u=t=>({who:'me',t}),b=(t,x)=>({who:'bot',t,...x});
const chats={
 orbit:[{day:'Today'},u('How is the Ortzi research going?'),b('Two of four reports are in. The protocol audit and the stack research still run in their own sessions.'),u('Tell me here when all four are in.'),{sep:'New'},b('Both research reports are in. Every item works without a plugin, except push.',{ul:['Push needs a small relay next to the gateway.','The steer bug is on the client side, so a new app can fix it.','The gateway here is six releases behind upstream.']})],
 s378:[{day:'Today'},u('Go.'),b("Views are a project's own thing now. Create, change, reorder, delete and restore work over REST, with tests. Next I change `list_issues` so that it takes a view id."),{who:'steer',t:'Keep the old filter parameters working for one release.'},b('Understood. The old parameters stay and map to an unsaved view, so both paths run the same query.',{code:'GET /api/issues?view=v_41\nGET /api/issues?status=todo&assignee=me   # still answers, same rows'})],
 s377:[{day:'Today'},u('Rebase MER-377 on main and push it, the branch is behind.'),b('The branch is rebased on main with no conflicts. All checks pass on the rebased commits. The remote still has the old commits, so the push must replace them.')],
 juno:[{day:'Today'},u('Book the car inspection for me, any morning in the next two weeks.'),b('The station has two morning slots in that range.')],
 sentinel:[{day:'Today'},u("Check last night's backup of the home server.")]
};
const asks={
 s377:{kind:'approval',title:'Orbit wants to run a command',cmd:'git push --force-with-lease origin mer-377',why:'It replaces the commits of the branch on the remote.',place:'Orbit › Meridian',wait:'4 min'},
 juno:{kind:'question',title:'Which slot do I book for the car inspection?',choices:['Tue 5 Jan, 09:20','Thu 7 Jan, 10:40'],place:'Juno',wait:'6 min'},
 ledger:{kind:'question',title:'Do I file the quarter with or without the travel?',choices:['With','Without'],place:'Ledger',wait:'now'}
};
return {bots,sessions,chats,asks,doing:{s378:'Running the server tests',sentinel:'Reading the backup log',saudit:'Reading the protocol',civic:'Reading the folder',juno:'Booking the slot',ledger:'Closing the quarter'}};
})();
