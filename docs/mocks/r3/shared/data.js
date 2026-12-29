/* Ortzi mocks · round 1 · shared sample content. Builders: read, do not edit.
   ALL CONTENT IS SAMPLE DATA. Bot and project names are real names from the owner's setup; every message, title,
   time and state is invented for the mock and is true at ONE moment: ORTZI.now.

   Model
   - A bot (a Hermes profile) has exactly ONE permanent conversation, its "bot chat", and any number of sessions.
   - A session belongs to one bot and to at most one project.
   - A conversation (bot chat or session) has its OWN state. States are independent:
       state:  'idle' | 'working' | 'needs'   ('needs' = an approval or a question waits for the owner)
       unread: true when a reply landed after the owner last opened it
   - RULE 1 of this product: a bot row shows the state of its BOT CHAT only. Work in a session never makes the
     bot chat look busy. Orbit below is the proof: its bot chat is idle while two of its sessions work.

   API (all read-only)
   - ORTZI.bots, ORTZI.projects, ORTZI.convs (map by id), ORTZI.models, ORTZI.efforts
   - ORTZI.conv(id)                 one conversation
   - ORTZI.bot(id)                  one bot
   - ORTZI.groups(botId)            [{project|null, name, sessions:[conv...], total}] newest first; 'No project' last
   - ORTZI.elsewhere(botId)         {working, needs, unread} counted over the bot's SESSIONS only (not the bot chat)
   - ORTZI.needs()                  conversations in state 'needs', oldest wait first
   - ORTZI.path(conv)               'Orbit' for a bot chat, 'Orbit › Meridian' for a session
   - ORTZI.transcript(id)           rows; see ROWS below
   - ORTZI.live(id)                 {status, elapsed, steps:[{at,text}], queued:[{text}]} or null when not working
   - ORTZI.request(id)              the open approval or question of a conversation in state 'needs', or null
   - ORTZI.search(q)                {botchats:[conv], sessions:[conv], more:[{title, where, at, why}]}
                                    q = '' returns the default list (same filters as the sidebar)

   ROWS  {role, blocks, at?, live?}
   - role 'user' | 'assistant' | 'steer' (a user message sent while the turn ran) | 'voice' (a voice note: has
     seconds and blocks = its transcript)
   - blocks: [{p:'text'} | {ul:['a','b']} | {code:'...', lang:'rust'}]   inline code is written `like this`
   - live: true on the assistant row that is still streaming
*/
(function () {
  var bots = [
    { id: 'juno',     name: 'Juno',     mark: 'Mo', chat: 'c_juno', face: { shape: 'squircle', color: '#1d1d1f' } },
    { id: 'orbit',    name: 'Orbit',    mark: 'Te', chat: 'c_orbit', face: { shape: 'circle', color: '#7a5af5' } },
    { id: 'sentinel', name: 'Sentinel', mark: 'Sy', chat: 'c_sentinel', face: { shape: 'cloud', color: '#9b9ba1' } },
    { id: 'civic',    name: 'Civic',    mark: 'Pr', chat: 'c_civic', face: { shape: 'hexagon', color: '#16a36a' } },
    { id: 'ledger',   name: 'Ledger',   mark: 'Ge', chat: 'c_ledger', face: { shape: 'pill', color: '#f0483e' } },
    { id: 'mirren',   name: 'Mirren',   mark: 'Ak', chat: 'c_mirren', face: { shape: 'drop', color: '#2f8ef0' } },
    { id: 'vesta',    name: 'Vesta',    mark: 'Om', chat: 'c_vesta', face: { shape: 'triangle', color: '#f5a524' } },
    { id: 'tinker',   name: 'Tinker',   mark: 'Bo', chat: 'c_tinker', face: { shape: 'circle', color: '#f2701d' } }
  ];

  var projects = [
    { id: 'p_meridian',   bot: 'orbit',    name: 'Meridian' },
    { id: 'p_ortzi',      bot: 'orbit',    name: 'Ortzi' },
    { id: 'p_harbor',     bot: 'orbit',    name: 'Harbor' },
    { id: 'p_home',       bot: 'juno',     name: 'Home' },
    { id: 'p_paperwork',  bot: 'juno',     name: 'Paperwork' },
    { id: 'p_devbox',     bot: 'sentinel', name: 'Devbox' },
    { id: 'p_homeserver', bot: 'sentinel', name: 'Home server' },
    { id: 'p_2026',       bot: 'ledger',   name: '2026' }
  ];

  var M = 'Opus 5.6', E = 'High';
  function bc(id, bot, o) { return Object.assign({ id: id, bot: bot, kind: 'botchat', project: null, title: 'Bot chat', state: 'idle', unread: false, model: M, effort: 'Medium' }, o); }
  function ss(id, bot, project, title, o) { return Object.assign({ id: id, bot: bot, kind: 'session', project: project, title: title, state: 'idle', unread: false, model: M, effort: E }, o); }

  var list = [
    // ---- bot chats (order = sidebar order)
    bc('c_juno', 'juno',         { state: 'needs', at: '6 min', preview: 'Which slot do I book for the car inspection?' }),
    bc('c_orbit', 'orbit',       { unread: true, at: '12 min', preview: 'Both research reports are in. Every item works without a plugin, except push.' }),
    bc('c_sentinel', 'sentinel', { state: 'working', at: 'now', elapsed: '2m 14s', preview: 'Check last night\'s backup of the home server.' }),
    bc('c_civic', 'civic',       { at: 'Sat', preview: 'The summary is in the folder.' }),
    bc('c_ledger', 'ledger',     { at: 'Fri', preview: 'Done.' }),
    bc('c_mirren', 'mirren',     { at: 'Thu', preview: 'Merged. The preview is up.' }),
    bc('c_vesta', 'vesta',       { at: '23 Dec', preview: 'Noted for Monday.' }),
    bc('c_tinker', 'tinker',     { at: '21 Dec', preview: 'OK.' }),

    // ---- Orbit › Meridian (41 sessions: 5 named here, 36 generated below)
    ss('s_mer378', 'orbit', 'p_meridian', 'MER-378 · Saved views: server', { state: 'working', at: 'now', elapsed: '11m 02s' }),
    ss('s_mer377', 'orbit', 'p_meridian', 'MER-377 · Workspace switch opens the last page', { state: 'needs', at: '4 min' }),
    ss('s_mer366', 'orbit', 'p_meridian', 'MER-366 · Saved views: contract', { at: '2 h' }),
    ss('s_mer357', 'orbit', 'p_meridian', 'MER-357 · Due reminders', { at: 'Yesterday' }),
    ss('s_mer342', 'orbit', 'p_meridian', 'MER-342 · Cloud plan', { at: 'Sat' }),

    // ---- Orbit › Ortzi
    ss('s_ortzi_audit', 'orbit', 'p_ortzi', 'Protocol audit', { state: 'working', at: 'now', elapsed: '3m 40s' }),
    ss('s_ortzi_stack', 'orbit', 'p_ortzi', 'UI stack research', { unread: true, at: '25 min' }),
    ss('s_ortzi_shape', 'orbit', 'p_ortzi', 'Shaping', { at: '1 h' }),

    // ---- Orbit › Harbor, and without a project
    ss('s_harbor_pub', 'orbit', 'p_harbor', 'Publish the site', { at: '22 Dec' }),
    ss('s_harbor_bug', 'orbit', 'p_harbor', 'Bug bash', { at: '21 Dec' }),
    ss('s_cron', 'orbit', null, 'Quick question about cron', { at: 'Fri' }),
    ss('s_talk', 'orbit', null, 'Talk outline', { at: '19 Dec' }),

    // ---- Juno
    ss('s_gift', 'juno', 'p_home', 'Gift ideas', { at: '3 h' }),
    ss('s_trip', 'juno', 'p_home', 'Weekend in Lisbon', { at: 'Sat' }),
    ss('s_forms', 'juno', 'p_paperwork', 'Forms for January', { at: '22 Dec' }),

    // ---- Sentinel
    ss('s_docker', 'sentinel', 'p_devbox', 'Rootless Docker migration', { at: 'Yesterday' }),
    ss('s_disk', 'sentinel', 'p_devbox', 'Disk usage report', { at: 'Sat' }),
    ss('s_backup', 'sentinel', 'p_homeserver', 'Backup schedule', { at: '20 Dec' }),

    // ---- Ledger
    ss('s_q4', 'ledger', 'p_2026', 'Q4 summary', { at: 'Fri' })
  ];

  // 36 older Meridian sessions so that "All 41" is real in the mock.
  var older = ['Board: one column per swipe', 'Inbox: read all', 'Daily view on My issues', 'Pulse', 'Native notifications', 'Desktop app updater',
    'Android activity screen', 'Epic archive', 'Recurring issues', 'Search reaches every page', 'Member avatars', 'Quiet hours',
    'Project icons', 'Issue links', 'Long-press menu on rows', 'Comment replies', 'Markdown checklists', 'Due dates in REST'];
  var n = 341;
  for (var i = 0; i < 36; i++) {
    var d = 20 - Math.floor(i / 3);
    list.push(ss('s_mer' + n, 'orbit', 'p_meridian', 'MER-' + n + ' · ' + older[i % older.length], { at: d + ' Dec', generated: true }));
    n -= (i % 3 === 0 ? 3 : 2);
  }

  var convs = {}, newCount = 0;
  list.forEach(function (c) { convs[c.id] = c; });

  // ---------------------------------------------------------------- transcripts
  function u(text, at) { return { role: 'user', blocks: [{ p: text }], at: at }; }
  function a(blocks, at, live) { return { role: 'assistant', blocks: blocks, at: at, live: !!live }; }

  var transcripts = {
    c_orbit: [
      u('How is the Ortzi research going?', '23:20'),
      a([{ p: 'Two of four reports are in. The protocol audit and the stack research still run in their own sessions under Ortzi.' }], '23:20'),
      u('Tell me here when all four are in.', '23:21'),
      a([{ p: 'Both research reports are in. Every item works without a plugin, except push.' },
         { ul: ['Push needs a small relay next to the gateway.', 'The steer bug is on the client side, so a new app can fix it.', 'The gateway here is six releases behind upstream.'] },
         { p: 'The reports are in `docs/research/`.' }], '23:28')
    ],

    // The hero conversation: a running turn with a steer in the middle and one queued message.
    s_mer378: [
      u('Take MER-378. It is the server part of saved views: REST, MCP and events.', '23:12'),
      a([{ p: 'Plan, in three steps:' },
         { ul: ['Views become a thing a project owns: create, change, reorder, delete, restore.', 'They appear in the snapshot and in the feeds.', '`list_issues` accepts a view.'] },
         { p: 'Each step has its own tests. I stop before the pull request.' }], '23:13'),
      u('Go.', '23:28'),
      a([{ p: 'Views are a project\'s own thing now. Create, change, reorder, delete and restore work over REST, with tests.' },
         { p: 'Next I change `list_issues` so that it takes a view id and drops the old filter parameters.' }], '23:34'),
      { role: 'steer', blocks: [{ p: 'Keep the old filter parameters working for one release.' }], at: '23:35' },
      a([{ p: 'Understood. The old parameters stay and map to an unsaved view, so both paths run the same query.' },
         { code: 'GET /api/issues?view=v_41\nGET /api/issues?status=todo&assignee=me   # still answers, same rows', lang: 'http' },
         { p: 'I added a test that compares the rows of both paths.' }], '23:39', true)
    ],

    s_mer377: [
      u('Rebase MER-377 on main and push it, the branch is behind.', '23:30'),
      a([{ p: 'The branch is rebased on main with no conflicts. All checks pass on the rebased commits.' },
         { p: 'The remote still has the old commits, so the push must replace them.' }], '23:36')
    ],

    c_juno: [
      u('Book the car inspection for me, any morning in the next two weeks.', '23:31'),
      a([{ p: 'The station has two morning slots in that range.' }], '23:34')
    ],

    c_sentinel: [
      u('Check last night\'s backup of the home server.', '23:37')
    ],

    s_ortzi_audit: [
      u('Audit the gateway protocol against the wishlist. Sources only, no changes.', '23:36')
    ],

    s_ortzi_stack: [
      u('Which UI stack fits a Rust core on desktop and Android?', '22:50'),
      a([{ p: 'Pure-Rust UI is not ready on Android for a text-heavy chat. Use native Compose there.' },
         { p: 'On desktop the report ranks two options: a native Rust UI, or a web UI in a Tauri shell. The second is the one you already ship.' }], '23:15')
    ]
  };

  // ---------------------------------------------------------------- running turns
  var live = {
    s_mer378: {
      status: 'Running the server tests', elapsed: '11m 02s',
      steps: [
        { at: '23:28', text: 'Read the contract and 6 source files' },
        { at: '23:30', text: 'Wrote the views table and its routes' },
        { at: '23:33', text: 'Ran the tests: 2 failed' },
        { at: '23:34', text: 'Fixed the reorder route' },
        { at: '23:36', text: 'Kept the old filter parameters' },
        { at: '23:38', text: 'Running the server tests' }
      ],
      queued: [{ text: 'When it is green, open the pull request.' }]
    },
    c_sentinel: {
      status: 'Comparing the snapshot with the source', elapsed: '2m 14s',
      steps: [{ at: '23:37', text: 'Listed last night\'s snapshots' }, { at: '23:38', text: 'Comparing the snapshot with the source' }],
      queued: []
    },
    s_ortzi_audit: {
      status: 'Reading the gateway source', elapsed: '3m 40s',
      steps: [{ at: '23:36', text: 'Opened the protocol file' }, { at: '23:37', text: 'Reading the gateway source' }],
      queued: []
    }
  };

  // ---------------------------------------------------------------- what needs the owner
  var requests = {
    s_mer377: {
      type: 'approval', waiting: '4 min',
      title: 'Orbit wants to run a command',
      command: 'git push --force-with-lease origin mer-377',
      reason: 'The branch is rebased. The remote still has the old commits.',
      actions: ['Deny', 'Always in this session', 'Allow once']   // the last one is the primary action
    },
    c_juno: {
      type: 'question', waiting: '6 min',
      title: 'Which slot do I book for the car inspection?',
      choices: ['Thu 31 Dec, 10:30', 'Fri 8 Jan, 12:00'],
      allowText: true
    }
  };

  // ---------------------------------------------------------------- finder extras (outside the sidebar's filters)
  var more = [
    { title: 'MER-203 · Android activity screen', where: 'Orbit › Meridian', at: '22 Dec', why: 'Archived' },
    { title: 'MER-90 · Push notifications', where: 'Orbit › Meridian', at: '20 Dec', why: 'Archived' },
    { title: 'Harbor redesign', where: 'Orbit › Harbor', at: '15 Dec', why: 'Archived' },
    { title: 'Saved searches idea', where: 'Orbit', at: '2 Dec', why: 'Chat' },
    { title: 'Fonts for the talk', where: 'Juno', at: '28 Nov', why: 'Chat' }
  ];

  var botMap = {}; bots.forEach(function (b) { botMap[b.id] = b; });
  var projMap = {}; projects.forEach(function (p) { projMap[p.id] = p; });

  function sessionsOfBot(botId) { return list.filter(function (c) { return c.bot === botId && c.kind === 'session' && !c.archived; }); }

  window.ORTZI = {
    sample: true,
    now: '2026-12-28T23:40:00+01:00',
    owner: 'Sam',
    bots: bots, projects: projects, convs: convs,
    // Sample list. A real gateway can offer far more, so the picker has a search.
    models: [
      { name: 'Fable 5.2', by: 'Anthropic' }, { name: 'Opus 5.6', by: 'Anthropic' }, { name: 'Opus 5.5', by: 'Anthropic' },
      { name: 'Sonnet 5.6', by: 'Anthropic' }, { name: 'Haiku 5.5', by: 'Anthropic' },
      { name: 'GPT-6.2 Sol', by: 'OpenAI' }, { name: 'GPT-6.2 Luna', by: 'OpenAI' }, { name: 'GPT-5.6 Sol', by: 'OpenAI' }, { name: 'GPT-5.6 Tera', by: 'OpenAI' },
      { name: 'Grok 4.6', by: 'xAI' }, { name: 'Grok Build 4.6', by: 'xAI' },
      { name: 'Gemini 3.5 Pro', by: 'Google' }, { name: 'Gemini 3.5 Flash', by: 'Google' },
      { name: 'GLM 5.3', by: 'OpenCode Go' }, { name: 'Kimi K3', by: 'OpenCode Go' }, { name: 'Qwen 4 Coder', by: 'OpenCode Go' }, { name: 'DeepSeek V4', by: 'OpenCode Go' },
      { name: 'Llama 5 405B', by: 'OpenRouter' }, { name: 'Mistral Large 3', by: 'OpenRouter' }, { name: 'Command R7', by: 'OpenRouter' },
      { name: 'Nova Pro 2', by: 'OpenRouter' }, { name: 'Hermes 5 70B', by: 'OpenRouter' },
      { name: 'Qwen 4 32B (local)', by: 'Ollama' }, { name: 'Gemma 4 27B (local)', by: 'Ollama' }
    ],
    recentModels: ['Opus 5.6', 'Fable 5.2', 'GPT-6.2 Sol'],
    // Every word of the query must be in the model name or the provider name.
    // Empty query: { recent: [...], groups: [{ by, models }] }. With a query: { flat: [...] } in list order.
    searchModels: function (q) {
      var all = this.models, words = (q || '').trim().toLowerCase().split(/\s+/).filter(Boolean);
      if (!words.length) {
        var groups = [], seen = {};
        all.forEach(function (m) { if (!seen[m.by]) { seen[m.by] = { by: m.by, models: [] }; groups.push(seen[m.by]); } seen[m.by].models.push(m); });
        var rec = this.recentModels.map(function (n) { return all.filter(function (m) { return m.name === n; })[0]; }).filter(Boolean);
        return { recent: rec, groups: groups, flat: null };
      }
      return { recent: [], groups: [], flat: all.filter(function (m) {
        var hay = (m.name + ' ' + m.by).toLowerCase();
        return words.every(function (w) { return hay.indexOf(w) !== -1; });
      }) };
    },
    efforts: ['Low', 'Medium', 'High'],

    conv: function (id) { return convs[id] || null; },
    bot: function (id) { return botMap[id] || null; },
    project: function (id) { return projMap[id] || null; },

    groups: function (botId) {
      var all = sessionsOfBot(botId), out = [];
      projects.filter(function (p) { return p.bot === botId; }).forEach(function (p) {
        var s = all.filter(function (c) { return c.project === p.id; });
        if (s.length) out.push({ project: p.id, name: p.name, sessions: s, total: s.length });
      });
      var none = all.filter(function (c) { return !c.project; });
      if (none.length) out.push({ project: null, name: 'No project', sessions: none, total: none.length });
      return out;
    },

    elsewhere: function (botId) {
      var r = { working: 0, needs: 0, unread: 0 };
      sessionsOfBot(botId).forEach(function (c) {
        if (c.state === 'working') r.working++;
        if (c.state === 'needs') r.needs++;
        if (c.unread) r.unread++;
      });
      return r;
    },

    needs: function () {
      return list.filter(function (c) { return c.state === 'needs' && !c.archived; }).sort(function (x, y) {
        return parseInt(requests[y.id].waiting, 10) - parseInt(requests[x.id].waiting, 10);
      });
    },

    path: function (c) {
      var b = botMap[c.bot].name;
      if (c.kind === 'botchat') return b;
      return c.project ? b + ' › ' + projMap[c.project].name : b;
    },

    // ---- round 3: where a new session can start, and how it starts.
    hasSessions: function (botId) { return sessionsOfBot(botId).length > 0; },
    // A flat list of places: each bot, and each project of each bot. One pick gives the bot and the project together.
    // Empty query: the recent places first (recent: true), then all. With a query: the matches, in list order.
    places: function (q) {
      var words = (q || '').trim().toLowerCase().split(/\s+/).filter(Boolean), out = [];
      bots.forEach(function (b) {
        out.push({ bot: b.id, project: null, label: b.name, sub: 'No project' });
        projects.filter(function (p) { return p.bot === b.id; }).forEach(function (p) {
          out.push({ bot: b.id, project: p.id, label: b.name + ' \u203a ' + p.name, sub: '' });
        });
      });
      if (words.length) return out.filter(function (x) { var hay = x.label.toLowerCase(); return words.every(function (w) { return hay.indexOf(w) !== -1; }); });
      var recent = [['orbit', 'p_meridian'], ['orbit', 'p_ortzi'], ['juno', null]].map(function (r) {
        var hit = out.filter(function (x) { return x.bot === r[0] && x.project === r[1]; })[0];
        return Object.assign({}, hit, { recent: true });
      });
      return recent.concat(out);
    },
    placeLabel: function (botId, projectId) { return botMap[botId].name + (projectId && projMap[projectId] ? ' \u203a ' + projMap[projectId].name : ''); },
    // The first message creates the session. It goes to the top of its project and it works. Returns the new id.
    createSession: function (botId, projectId, text, model, effort) {
      newCount++;
      var t = String(text || '').replace(/\s+/g, ' ').trim();
      var title = t.length > 44 ? t.slice(0, 44).replace(/\s+\S*$/, '') + '\u2026' : (t || 'New session');
      var c = ss('s_new' + newCount, botId, projectId || null, title, { state: 'working', at: 'now', elapsed: '0s', created: true });
      if (model) c.model = model; if (effort) c.effort = effort;
      list.unshift(c); convs[c.id] = c;
      transcripts[c.id] = [u(t, '23:40')];
      live[c.id] = { status: 'Starting', elapsed: '0s', steps: [{ at: '23:40', text: 'Starting' }], queued: [], simulated: true };
      return c.id;
    },

    // ---- round 2: archive and read state. They change the data in place; paint again after a call.
    canArchive: function (id) { var c = convs[id]; return !!c && c.kind === 'session' && c.state === 'idle' && !c.archived; },
    whyNotArchive: function (id) {
      var c = convs[id]; if (!c) return '';
      if (c.kind === 'botchat') return 'A bot chat stays';
      if (c.state === 'working') return 'Working. Stop it first';
      if (c.state === 'needs') return 'It waits for your answer';
      return '';
    },
    archive: function (id) { if (!this.canArchive(id)) return false; var c = convs[id]; c.archived = true; c.wasUnread = c.unread; c.unread = false; return true; },
    restore: function (id) { var c = convs[id]; if (!c || !c.archived) return false; c.archived = false; c.unread = !!c.wasUnread; return true; },
    setUnread: function (id, on) { var c = convs[id]; if (!c || c.archived) return false; c.unread = !!on; return true; },

    transcript: function (id) { return transcripts[id] || []; },
    live: function (id) { return live[id] || null; },
    request: function (id) { return requests[id] || null; },

    search: function (q) {
      q = (q || '').trim().toLowerCase();
      function hit(c) {
        if (!q) return true;
        var hay = (c.title + ' ' + botMap[c.bot].name + ' ' + (c.project ? projMap[c.project].name : '') + ' ' + (c.preview || '')).toLowerCase();
        return hay.indexOf(q) !== -1;
      }
      var botchats = list.filter(function (c) { return c.kind === 'botchat' && hit(c); });
      var sessions = list.filter(function (c) { return c.kind === 'session' && !c.archived && hit(c); });
      if (!q) sessions = sessions.filter(function (c) { return !c.generated; }).slice(0, 8);
      var extra = more.filter(function (m) { return q && (m.title + ' ' + m.where).toLowerCase().indexOf(q) !== -1; });
      // Sessions archived in this visit come first in the dimmed group, also with an empty query.
      var mine = list.filter(function (c) { return c.archived && hit(c); }).map(function (c) {
        return { id: c.id, title: c.title, where: botMap[c.bot].name + (c.project ? ' \u203a ' + projMap[c.project].name : ''), at: 'now', why: 'Archived' };
      });
      extra = mine.concat(extra);
      return { botchats: botchats, sessions: sessions, more: extra };
    }
  };
})();
