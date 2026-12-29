/* Ortzi mocks · round 3 · the desktop app: a rail of faces, then the sessions of the selected bot.
   A bot without sessions has no sessions column. A new session is a draft for one place.
   Every screen change goes through the hash; see route() and landFromSheet() for the Back contract. */
(function () {
  'use strict';
  var O = window.ORTZI, IC = window.ICON, FACE = window.FACE, doc = document;
  function $(id) { return doc.getElementById(id); }

  var appEl = $('app');
  var mq = window.matchMedia('(max-width: 699.98px)');
  var reduce = window.matchMedia('(prefers-reduced-motion: reduce)');
  if (mq.matches) return;   // round 2: B has no phone layout; index.html already sent the browser to direction A
  var phone = false;
  var MAC = /Mac|iPhone|iPad/.test(navigator.platform || '');
  function modk(k) { return MAC ? '\u2318' + k : 'Ctrl ' + k; }
  var NOW = O.now.slice(11, 16), T0 = Date.now();
  var MARKL = { needs: 'Needs you', work: 'Working', unread: 'Unread', none: '' };
  function allConvs() { return Object.keys(O.convs).map(function (k) { return O.convs[k]; }); }   // sessions can be created now

  var M = { view: '', conv: null, bot: 'orbit' };   // what the hash says
  var L = {}, V = {};                                // local changes per conversation; new, empty sessions
  var lastConv = null, colChoice = {}, filterText = '';   // colChoice: his open or closed choice of the sessions column, per bot
  var lastHash = null, lastSt = null, replacing = false, pending = null;
  var fSel = 0, fItems = [];
  var vTimer = null, vStart = 0, vPhase = 0;
  var botsMode = 'rail', lastBotsP = null;           // column 1: a rail of faces (default) or a list
  try { if (window.localStorage.getItem('ortzi.b.bots') === 'list') botsMode = 'list'; } catch (err) { /* private mode */ }
  var cardT = null, cardBot = null, cardMuted = null, needsOpen = null, needsT = null;
  var archStack = [], toastT = null;
  var FOLD_KEY = 'ortzi.b.folded', folded = loadFolded(), foldStatic = false;   // collapsed projects, per bot and project
  var mQuery = '', mSel = -1, mItems = [], placeFrom = null, pendingRep = null;
  function loadFolded() { try { return JSON.parse(window.localStorage.getItem(FOLD_KEY) || '{}') || {}; } catch (err) { return {}; } }
  function saveFolded() { if (foldStatic) return; try { window.localStorage.setItem(FOLD_KEY, JSON.stringify(folded)); } catch (err) { /* private mode */ } }
  function gkey(bot, project) { return bot + '|' + (project || 'none'); }
  var EASE = 'cubic-bezier(.22, 1, .36, 1)';

  // ------------------------------------------------------------------ helpers
  function esc(s) { return String(s).replace(/[&<>"]/g, function (ch) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[ch]; }); }
  function inline(s) { return esc(s).replace(/`([^`]+)`/g, '<code>$1</code>'); }
  function lower(s) { return s.charAt(0).toLowerCase() + s.slice(1); }
  function enter(el, frames, ms) {
    if (!el || !el.animate || doc.visibilityState !== 'visible' || reduce.matches) return;
    el.animate(frames, { duration: ms || 220, easing: 'cubic-bezier(.22, 1, .36, 1)' });
  }
  var RISE = [{ opacity: 0, transform: 'translateY(6px)' }, { opacity: 1, transform: 'none' }];

  // A new session is a draft: an empty chat for one place (a bot, or a bot and a project). The first message creates it.
  function draftId(bot, project) { return 'd|' + bot + '|' + (project || ''); }
  function draftHash(bot, project) { return '#new?bot=' + bot + (project ? '&project=' + project : ''); }
  function conv(id) {
    var c = O.conv(id); if (c) return c;
    var m = /^d\|(\w+)\|(\w*)$/.exec(id || '');
    if (m && O.bot(m[1])) return V[id] || (V[id] = { id: id, bot: m[1], kind: 'draft', project: m[2] || null, title: 'New session', state: 'idle', unread: false, model: 'Opus 5.6', effort: 'High', at: 'now', fresh: true });
    return null;
  }
  function cur() { return M.conv ? conv(M.conv) : null; }
  function loc(id) { return L[id] || (L[id] = { rows: [], queue: null }); }
  function queueOf(id) {
    var l = loc(id);
    if (!l.queue) { var lv = O.live(id); l.queue = lv ? lv.queued.map(function (q) { return { text: q.text }; }) : []; }
    return l.queue;
  }
  function parseEl(s) { var m = /(?:(\d+)m\s*)?(\d+)s/.exec(s || ''); return m ? (+(m[1] || 0)) * 60 + (+m[2]) : 0; }
  function turnOf(id) {
    var l = loc(id);
    if (l.turn) return { status: l.turn.status, base: 0, t0: l.turn.t0, steps: [{ at: l.turn.at, text: l.turn.status }], sim: true };
    var lv = O.live(id);
    if (lv && !l.stopped) return { status: lv.status, base: parseEl(lv.elapsed), t0: l.t0 || T0, steps: lv.steps, sim: !!lv.simulated };
    return null;
  }
  function fmtEl(t) {
    var s = t.base + Math.floor((Date.now() - t.t0) / 1000), m = Math.floor(s / 60), r = s % 60;
    return m ? m + 'm ' + (r < 10 ? '0' : '') + r + 's' : r + 's';
  }
  function reqOf(id) { return loc(id).answer ? null : O.request(id); }

  // Rule 1: a state belongs to one conversation. Nothing here reads another conversation.
  function stateOf(c) {
    var l = loc(c.id);
    if (l.turn) return 'working';
    if (c.state === 'needs') return l.answer ? 'idle' : 'needs';
    if (c.state === 'working') return l.stopped ? 'idle' : 'working';
    return 'idle';
  }
  function unreadOf(c) { return !!c.unread && !loc(c.id).read; }
  function markOf(c) { var s = stateOf(c); return s === 'needs' ? 'needs' : s === 'working' ? 'work' : unreadOf(c) ? 'unread' : 'none'; }
  function mk(kind, label) { return '<i class="mk mk-' + kind + '"' + (label ? ' role="img" aria-label="' + label + '"' : ' aria-hidden="true"') + '></i>'; }

  // "Elsewhere": the other conversations of a bot. Bot rows count sessions only; inside a conversation the
  // sessions button counts everything of that bot except the open conversation.
  function elsewhere(botId, exceptId, withChat) {
    var r = { needs: 0, working: 0, unread: 0 };
    allConvs().forEach(function (c) {
      if (c.bot !== botId || c.id === exceptId || c.archived || (c.kind === 'botchat' && !withChat)) return;
      var s = stateOf(c);
      if (s === 'needs') r.needs++; else if (s === 'working') r.working++;
      if (unreadOf(c)) r.unread++;
    });
    return r;
  }
  function capText(e) {
    var p = [];
    if (e.needs) p.push(e.needs + (e.needs === 1 ? ' needs you' : ' need you'));
    if (e.working) p.push(e.working + ' working');
    if (e.unread) p.push(e.unread + ' unread');
    return p.join(', ');
  }
  function cap(e, cls) {
    var any = e.needs || e.working || e.unread;
    return '<span class="cap' + (any ? '' : ' cap-0') + (cls ? ' ' + cls : '') + '">' + IC('layers', phone ? 18 : 13) +
      (e.needs ? mk('needs') : '') + (e.working ? mk('work') : '') + (e.unread ? mk('unread') : '') + '</span>';
  }

  // ------------------------------------------------------------------ hash
  function curHash() { var h = window.location.hash; return h && h !== '#' ? h : '#home'; }
  function parseHash(h) { var s = h.replace(/^#/, ''), i = s.indexOf('?'); return { view: i < 0 ? s : s.slice(0, i), q: new URLSearchParams(i < 0 ? '' : s.slice(i + 1)) }; }
  function build(view, q) { var s = q.toString(); return '#' + view + (s ? '?' + s : ''); }
  function setP(h, k, v) { var p = parseHash(h); p.q.set(k, v); return build(p.view, p.q); }
  function dropP(h, keys) { var p = parseHash(h); keys.forEach(function (k) { p.q.delete(k); }); return build(p.view, p.q); }
  function hashFor(id) {
    if (id.indexOf('d|') === 0) { var p = id.split('|'); return draftHash(p[1], p[2]); }
    return id === 's_mer378' ? '#chat' : id === 's_mer377' ? '#approval' : id === 'c_juno' ? '#question' : '#c/' + id;
  }
  function go(h, rep) {
    if (h === curHash()) return;
    if (rep) { replacing = true; window.location.replace(h); } else window.location.hash = h;
  }
  function setEntry(h, prev, depth) { window.history.replaceState({ o: 1, prev: prev, depth: depth }, '', h); }
  function pushEntry(h, prev, depth) { window.history.pushState({ o: 1, prev: prev, depth: depth }, '', h); }
  function fire() { window.dispatchEvent(new HashChangeEvent('hashchange')); }

  function resolve(h) {
    var p = parseHash(h), v = p.view, q = p.q, m = { view: v, conv: null, finder: false, sheet: false, q: '' };
    if (v === 'home') {
      m.conv = phone ? null : 'c_orbit';
      var sb = q.get('sessions');
      if (sb && O.bot(sb)) { m.conv = O.bot(sb).chat; m.sheet = true; }
    } else if (v === 'chat') m.conv = 's_mer378';
    else if (v === 'approval') m.conv = 's_mer377';
    else if (v === 'question') m.conv = 'c_juno';
    else if (v.indexOf('c/') === 0 && conv(v.slice(2))) { m.conv = v.slice(2); m.view = 'c'; }
    else if (v === 'bot' && O.bot(q.get('id'))) m.conv = O.bot(q.get('id')).chat;
    else if (v === 'new' && O.bot(q.get('bot'))) {
      var pj = O.project(q.get('project') || '');
      m.conv = draftId(q.get('bot'), pj && pj.bot === q.get('bot') ? pj.id : null); m.draft = true;
    }
    else if (v === 'finder' || v === 'places') { m.finder = true; m.places = v === 'places'; m.q = q.get('q') || ''; m.conv = lastConv || 'c_orbit'; }
    else return null;
    if (v !== 'home' && m.conv && q.get('sessions')) m.sheet = true;
    m.details = q.get('details') === '1' && !!m.conv;
    m.model = q.get('model') === '1' && !!m.conv;
    m.voice = q.get('voice') === '1' && !!m.conv;
    m.demo = q.get('demo') === '1';
    m.col = q.get('col');
    m.botsP = q.get('bots');
    m.mq = q.get('mq') || '';
    m.folded = q.get('folded') === '1';
    m.bot = m.conv ? conv(m.conv).bot : (M.bot || 'orbit');
    return m;
  }

  function route() {
    if (pending) { var id = pending; pending = null; landFromSheet(id); return; }
    var h = curHash(), st = window.history.state;
    if (pendingRep) {                       // a place picked from a draft's chip: the new draft takes the old draft's entry
      var ph = pendingRep; pendingRep = null;
      if (ph !== h) { lastSt = st || lastSt; replacing = true; window.location.replace(ph); return; }
    }
    if (!st || st.o !== 1) {
      st = replacing && lastSt ? { o: 1, prev: lastSt.prev, depth: lastSt.depth }
        : lastHash ? { o: 1, prev: lastHash, depth: lastSt.depth + 1 } : { o: 1, prev: null, depth: 0 };
      window.history.replaceState(st, '', window.location.href);
    }
    replacing = false;
    var m = resolve(h);
    if (!m) { window.history.replaceState(st, '', '#home'); h = '#home'; m = resolve(h); }   // unknown view, and #push
    lastSt = st; lastHash = h;
    var prev = M; M = m;
    if (prev.conv && prev.conv !== M.conv) loc(prev.conv).read = true;   // a reply stops being new when he leaves it
    if (M.conv) lastConv = M.conv;
    if (M.col === '0') colChoice[M.bot] = true; else if (M.col === '1') colChoice[M.bot] = false;
    if (M.folded && !foldStatic) {          // #home?folded=1: a static state for the review; it never writes to localStorage
      foldStatic = true; folded = {};
      O.groups('orbit').forEach(function (g) { folded[gkey('orbit', g.project)] = true; });
    } else if (!M.folded && foldStatic) { foldStatic = false; folded = loadFolded(); }
    var oc = cur();                         // a session opened from the finder or from Needs you opens its project
    if (oc && oc.kind === 'session' && prev.view && prev.conv !== M.conv && folded[gkey(oc.bot, oc.project)]) { delete folded[gkey(oc.bot, oc.project)]; saveFolded(); }
    if (!M.finder) placeFrom = null;
    if ((M.botsP === 'rail' || M.botsP === 'list') && M.botsP !== lastBotsP) botsMode = M.botsP;   // for the review; not stored
    lastBotsP = M.botsP || null;
    paint(prev);
  }

  /* Back on the phone. The sheet is transient: Back closes it, and a pick never leaves it on the stack.
     A session opened through the sheet always sits directly on top of its bot chat, so Back from a session
     shows the bot chat and Back again shows home. Switching between sessions replaces, it does not pile up. */
  function pickFromSheet(id) {
    var st = window.history.state || { prev: null, depth: 0 };
    var base = M.view === 'home' ? hashFor(M.conv) : dropP(curHash(), ['sessions']);
    if (st.prev === base) { pending = id; window.history.back(); return; }
    setEntry(base, st.prev, st.depth);      // the sheet was a deep link: the entry becomes its conversation
    landFromSheet(id);
  }
  function landFromSheet(id) {              // the current entry is the conversation that was under the sheet
    var st = window.history.state || { prev: null, depth: 0 }, here = curHash();
    var under = conv(resolve(here).conv), t = conv(id);
    if (!t || !under || t.id === under.id) { fire(); return; }
    var TH = hashFor(O.bot(t.bot).chat), H = hashFor(id);
    if (t.kind === 'botchat') {
      if (st.prev === TH) { window.history.back(); return; }
      setEntry(TH, st.prev, st.depth);
    } else if (under.kind === 'botchat') pushEntry(H, here, st.depth + 1);
    else if (st.prev === TH) setEntry(H, st.prev, st.depth);
    else { setEntry(TH, st.prev, st.depth); pushEntry(H, TH, st.depth + 1); }
    fire();
  }
  function openSheetFromHome(botId) {       // home › bot chat › sheet, so Back from the sheet shows the bot chat
    var st = window.history.state || { depth: 0 }, TH = hashFor(O.bot(botId).chat);
    pushEntry(TH, curHash(), st.depth + 1);
    pushEntry(setP(TH, 'sessions', '1'), TH, st.depth + 2);
    fire();
  }
  function closeOverlay(keys) {
    var target = dropP(curHash(), keys), st = window.history.state;
    if (st && st.prev === target) window.history.back(); else go(target, true);
  }
  function closeSheet() {
    if (M.view === 'home') go(hashFor(M.conv), true); else closeOverlay(['sessions']);
  }
  function closeFinder() {
    var st = window.history.state;
    if (st && st.depth > 0 && st.prev) window.history.back();
    else go(lastConv && !phone ? hashFor(lastConv) : '#home', true);
  }
  function up() {
    var st = window.history.state;
    if (st && st.depth > 0) window.history.back(); else go('#home', true);
  }

  // ------------------------------------------------------------------ paint
  function paint(prev) {
    var changed = !prev || prev.conv !== M.conv, modeChanged = !prev || !!prev.voice !== !!M.voice;
    appEl.classList.toggle('is-conv', !!M.conv);
    appEl.classList.toggle('sheet-open', !!M.sheet);
    appEl.classList.toggle('bots-rail', botsMode === 'rail');
    appEl.classList.toggle('bots-list', botsMode === 'list');
    syncCols();
    renderCol1();
    renderCol2(changed);
    var c = cur();
    if (c) {
      renderHead(c);
      if (changed || modeChanged || !$('compw').firstChild) renderComposer(c);
      renderTranscript(c); renderDock(c); syncComposer(c);
      if (changed) { scrollTail(); if (phone && prev && prev.view) enter($('main'), [{ opacity: 0, transform: 'translateX(14px)' }, { opacity: 1, transform: 'none' }], 200); }
    }
    renderPop();
    renderFinder();
    if (!M.finder && c && !M.voice && !M.model && (doc.activeElement === doc.body || !doc.activeElement || ((M.demo || M.draft) && changed))) {
      var ta = $('ta'); if (ta) ta.focus({ preventScroll: true });
    }
  }
  function refresh() {
    var c = cur();
    renderCol1(); renderCol2(false);
    if (!c) return;
    renderHead(c); renderTranscript(c); renderDock(c); syncComposer(c); scrollTail();
    if (M.details && !turnOf(c.id)) closeOverlay(['details']); else renderPop();
  }
  // No sessions, no sessions column. Otherwise the column follows his own choice for this bot.
  function colOff() { return !O.hasSessions(M.bot) || !!colChoice[M.bot]; }
  function syncCols() { var off = colOff(); appEl.classList.toggle('col2-off', off); $('col2').inert = off; }
  function focusKey(el) {
    var a = doc.activeElement;
    if (!a || !el.contains(a) || !a.getAttribute) return null;
    if (a.getAttribute('data-fk')) return '[data-fk="' + a.getAttribute('data-fk') + '"]';
    if (!a.getAttribute('href')) return null;
    return (a.classList.contains('nrow') ? '.nrow' : a.classList.contains('brow') ? '.brow' : '.srow') + '[href="' + a.getAttribute('href') + '"]';
  }
  function refocus(el, key) { if (key) { var n = el.querySelector(key); if (n) n.focus({ preventScroll: true }); } }

  // ---- column 1: a rail of faces (default) or a list of tall bot rows. It never holds sessions.
  function activeNeeds() { return O.needs().filter(function (c) { return stateOf(c) === 'needs'; }); }
  function chatLine(c) {                    // line 2 of a bot row: the request title when the bot chat waits for him
    var rq = stateOf(c) === 'needs' ? O.request(c.id) : null;
    return rq ? rq.title : (c.preview || '');
  }
  function elseLine(e) {
    var p = [];
    if (e.needs) p.push(e.needs + (e.needs === 1 ? ' needs you' : ' need you'));
    if (e.working) p.push(e.working + ' working');
    if (e.unread) p.push(e.unread + ' unread');
    return p.length ? 'Sessions · ' + p.join(' · ') : '';
  }
  function needRow(c) {
    var rq = O.request(c.id);
    return '<a class="navrow nrow" href="' + hashFor(c.id) + '" data-conv="' + c.id + '">' + FACE(c.bot, 22) +
      '<span class="nx"><span class="nt">' + esc(rq.title) + '</span><span class="nm cut">' + esc(O.path(c)) + ' · ' + esc(rq.waiting) + '</span></span>' + mk('needs', 'Needs you') + '</a>';
  }
  function botRow(b, i) {
    var c = O.conv(b.chat), m = markOf(c), e = elsewhere(b.id, null, false), any = e.needs || e.working || e.unread, el = elseLine(e);
    var label = b.name + '. Bot chat' + (m !== 'none' ? ': ' + MARKL[m].toLowerCase() : '') + '.' + (el ? ' ' + el + '.' : '');
    return '<a class="navrow brow' + (b.id === M.bot && M.conv ? ' on' : '') + '" href="' + hashFor(c.id) + '" data-conv="' + c.id + '" data-bot="' + b.id + '" data-mark="' + m + '" aria-label="' + esc(label) + '"' +
      (botsMode === 'list' ? ' title="' + esc((el ? el + ' · ' : '') + modk(i + 1)) + '"' : b.id === M.bot && M.conv ? ' title="' + esc(b.name + (el ? ' · ' + el : '')) + '"' : '') + '>' +
      '<span class="bf">' + FACE(b.id, 44) + (m !== 'none' ? '<i class="rm rm-top" data-k="' + m + '"></i>' : '') + (any ? '<i class="rm rm-bot' + (e.needs ? ' att' : '') + '"></i>' : '') + '</span>' +
      '<span class="bt"><span class="b1"><b class="bn cut">' + esc(b.name) + '</b><span class="bat">' + esc(c.at) + '</span></span>' +
      '<span class="b2"><span class="bp cut">' + esc(chatLine(c)) + '</span>' + (m !== 'none' ? mk(m) : '') + '</span></span></a>';
  }
  function renderCol1() {
    var el = $('col1'), keep = focusKey(el), rail = botsMode === 'rail', needs = activeNeeds();
    var h = '<div class="c1top">' +
      '<button class="ib" data-act="bots" aria-pressed="' + (!rail) + '" aria-label="' + (rail ? 'Show the bots as a list' : 'Show the bots as faces only') + '" title="' + (rail ? 'Show names' : 'Faces only') + ' (' + modk('B') + ')">' + IC('menu', 18) + '</button>' +
      '<button class="searchbtn" data-act="finder" aria-label="Search" title="Search (' + modk('K') + ')">' + IC('search', rail ? 18 : 15) + '<span>Search</span><kbd>' + modk('K') + '</kbd></button>' +
      '<button class="ib" data-act="places" aria-haspopup="dialog" aria-label="New session in a place you pick" title="New session in\u2026 (\u21e7\u2318N)">' + IC('plus', 18) + '</button></div>';
    if (needs.length) h += rail
      ? '<button class="needbtn" data-act="needs" aria-haspopup="dialog" aria-expanded="' + (needsOpen === 'pin') + '" aria-label="Needs you: ' + needs.length + '"><span>' + needs.length + '</span></button>'
      : '<section class="sec" aria-label="Needs you"><h2 class="sec-h">Needs you</h2>' + needs.map(needRow).join('') + '</section>';
    h += '<section class="sec" aria-label="Bots">' + (rail ? '' : '<h2 class="sec-h">Bots</h2>') + O.bots.map(botRow).join('') + '</section>';
    el.innerHTML = h;
    hideCard();
    refocus(el, keep);
    if (needsOpen && rail && needs.length) paintNeeds(); else closeNeeds();
  }
  function setBots(mode, store) {
    botsMode = mode;
    if (store) try { window.localStorage.setItem('ortzi.b.bots', mode); } catch (err) { /* private mode */ }
    appEl.classList.toggle('bots-rail', mode === 'rail');
    appEl.classList.toggle('bots-list', mode === 'list');
    closeNeeds(); renderCol1(); hideToast();
    window.setTimeout(function () { placePop(); updateJump(); }, 200);
  }

  // The rail explains itself on hover and on keyboard focus: a card with the name, the time, the preview and the
  // sessions sentence. The first card waits a moment; the next face shows its card at once.
  function cardHtml(b) {
    var c = O.conv(b.chat), m = markOf(c), e = elsewhere(b.id, null, false), el = elseLine(e);
    return '<div class="rc-1"><b class="cut">' + esc(b.name) + '</b>' + (m !== 'none' ? mk(m, MARKL[m]) : '') + '<span class="rc-at">' + esc(c.at) + '</span></div>' +
      '<p class="rc-p' + (m === 'unread' || m === 'needs' ? ' strong' : '') + '">' + esc(chatLine(c)) + '</p>' +
      (el ? '<p class="rc-e">' + (e.needs ? mk('needs') : '') + esc(el) + '</p>' : '');
  }
  function showCard(row) {
    var b = row && O.bot(row.dataset.bot), card = $('rcard');
    if (!b || botsMode !== 'rail' || cardMuted === b.id || needsOpen) return;
    if (b.id === M.bot && M.conv) return;   // the selected bot is already named in the column next to it
    var fresh = card.hidden;
    card.innerHTML = cardHtml(b); card.hidden = false; cardBot = b.id;
    var r = row.getBoundingClientRect(), hh = card.offsetHeight;
    card.style.left = (r.right + 12) + 'px';
    card.style.top = Math.max(8, Math.min(window.innerHeight - hh - 8, r.top + r.height / 2 - hh / 2)) + 'px';
    if (fresh) enter(card, [{ opacity: 0, transform: 'translateX(-4px)' }, { opacity: 1, transform: 'none' }], 120);
  }
  function hideCard() { window.clearTimeout(cardT); var card = $('rcard'); if (card) card.hidden = true; cardBot = null; }
  function paintNeeds() {
    var p = $('npanel'), btn = $('col1').querySelector('.needbtn'); if (!btn) { closeNeeds(); return; }
    p.innerHTML = '<div class="sec-h">Needs you</div>' + activeNeeds().map(needRow).join('');
    p.hidden = false;
    var r = btn.getBoundingClientRect();
    p.style.left = (r.right + 12) + 'px'; p.style.top = Math.max(8, r.top - 6) + 'px';
    btn.setAttribute('aria-expanded', 'true');
  }
  function openNeeds(mode) {
    if (needsOpen === 'pin' && mode === 'hover') return;
    var fresh = !needsOpen; needsOpen = mode; window.clearTimeout(needsT); hideCard(); paintNeeds();
    if (fresh) enter($('npanel'), [{ opacity: 0, transform: 'translateX(-4px)' }, { opacity: 1, transform: 'none' }], 120);
  }
  function closeNeeds() {
    needsOpen = null; window.clearTimeout(needsT);
    var p = $('npanel'); if (p) p.hidden = true;
    var btn = $('col1').querySelector('.needbtn'); if (btn) btn.setAttribute('aria-expanded', 'false');
  }
  function railOver(e) {
    if (botsMode !== 'rail') return;
    var t = e.target, row = t.closest('.brow'), nb = t.closest('.needbtn, .npanel');
    if (nb) { window.clearTimeout(needsT); if (!needsOpen) openNeeds('hover'); return; }
    if (!row || row.contains(e.relatedTarget)) return;
    if (cardMuted && cardMuted !== row.dataset.bot) cardMuted = null;
    window.clearTimeout(cardT);
    if (cardBot) showCard(row); else cardT = window.setTimeout(function () { showCard(row); }, 140);
  }
  function railOut(e) {
    var t = e.target, row = t.closest('.brow'), nb = t.closest('.needbtn, .npanel'), to = e.relatedTarget;
    if (nb) { if (needsOpen === 'hover' && !(to && to.closest && to.closest('.needbtn, .npanel'))) needsT = window.setTimeout(closeNeeds, 220); return; }
    if (!row || row.contains(to)) return;
    if (cardMuted === row.dataset.bot) cardMuted = null;
    window.clearTimeout(cardT); cardT = window.setTimeout(hideCard, 90);
  }
  $('col1').addEventListener('mouseover', railOver);
  $('col1').addEventListener('mouseout', railOut);
  $('npanel').addEventListener('mouseover', railOver);
  $('npanel').addEventListener('mouseout', railOut);
  $('col1').addEventListener('focusin', function (e) {
    var row = e.target.closest('.brow'); if (!row) { hideCard(); return; }
    if (cardMuted && cardMuted !== row.dataset.bot) cardMuted = null;
    if (row.matches(':focus-visible')) showCard(row);
  });
  $('col1').addEventListener('focusout', function (e) { if (!(e.relatedTarget && e.relatedTarget.closest && e.relatedTarget.closest('.brow'))) hideCard(); });

  // ---- column 2 (the sheet on the phone): the selected bot, its bot chat, a filter, every project and session
  function canArch(c) { return c.kind === 'session' && stateOf(c) === 'idle' && O.canArchive(c.id); }
  function srow(c) {
    var m = markOf(c), on = c.id === M.conv, can = canArch(c);
    return '<div class="srw' + (can ? ' can' : '') + '"><a class="navrow srow' + (on ? ' on' : '') + '" href="' + hashFor(c.id) + '" data-conv="' + c.id + '" data-mark="' + m + '"' + (on ? ' aria-current="page"' : '') + '>' +
      mk(m, MARKL[m]) + '<span class="st cut">' + esc(c.title) + '</span><span class="sat">' + esc(c.at) + '</span></a>' +
      (can ? '<button class="arch" data-act="arch" data-id="' + c.id + '" tabindex="-1" title="Archive (E)" aria-label="Archive ' + esc(c.title) + '">' + IC('archive', 15) + '</button>' : '') + '</div>';
  }
  function bcRow(b) {                       // the pinned bot chat: two lines, because the rail shows no preview
    var c = O.conv(b.chat), m = markOf(c), on = c.id === M.conv;
    return '<a class="navrow srow bcrow' + (on ? ' on' : '') + '" href="' + hashFor(c.id) + '" data-conv="' + c.id + '" data-mark="' + m + '"' + (on ? ' aria-current="page"' : '') + '>' + mk(m, MARKL[m]) +
      '<span class="bc-t"><span class="b1"><span class="st cut">Bot chat</span><span class="sat">' + esc(c.at) + '</span></span><span class="bc-p cut">' + esc(chatLine(c)) + '</span></span></a>';
  }
  function rank(c) { if (c.created) return -1; var m = markOf(c); return m === 'needs' ? 0 : m === 'work' ? 1 : m === 'unread' ? 2 : 3; }
  function groupMark(ss) {                  // one quiet mark for a collapsed project: the strongest thing inside
    var best = 3;
    ss.forEach(function (c) { var m = markOf(c); best = Math.min(best, m === 'needs' ? 0 : m === 'work' ? 1 : m === 'unread' ? 2 : 3); });
    return ['needs', 'work', 'unread', 'none'][best];
  }
  function plusTip(bot, project) {          // the place is known from where the control sits
    var c = cur(), same = c && c.kind !== 'draft' && c.bot === bot && (c.project || null) === (project || null);
    return 'New session in ' + O.placeLabel(bot, project) + (same ? ' (\u2318N)' : '');
  }
  function renderSess() {
    var list = $('c2list'); if (!list) return;
    var bot = $('col2').dataset.bot || M.bot, q = filterText.trim().toLowerCase(), h = '', top = list.scrollTop, keep = focusKey(list);
    O.groups(bot).forEach(function (g) {
      var ss = g.sessions.filter(function (c) { return !q || c.title.toLowerCase().indexOf(q) !== -1 || g.name.toLowerCase().indexOf(q) !== -1; });
      if (!ss.length) return;
      ss = ss.slice().sort(function (a, b) { return rank(a) - rank(b); });   // a new session first, then the active ones, then the data order
      var k = gkey(bot, g.project), shut = !q && !!folded[k], gm = groupMark(g.sessions), place = O.placeLabel(bot, g.project);
      h += '<section class="grp" data-g="' + esc(g.name) + '" data-k="' + k + '" aria-label="' + esc(g.name) + '"><div class="ghw">' +
        '<button class="gh" data-act="fold" data-k="' + k + '" data-fk="g:' + k + '" aria-expanded="' + (!shut) + '">' + IC('chevron-right', 13) +
        '<span class="gname cut">' + esc(g.name) + '</span><span class="gcount">' + g.sessions.length + '</span>' + (shut && gm !== 'none' ? mk(gm, MARKL[gm]) : '') + '</button>' +
        '<button class="gplus" data-act="newin" data-bot="' + bot + '" data-project="' + (g.project || '') + '" data-fk="p:' + k + '" title="' + esc(plusTip(bot, g.project)) + '" aria-label="New session in ' + esc(place) + '">' + IC('plus', 15) + '</button></div>' +
        '<div class="grows"' + (shut ? ' hidden' : '') + '>' + ss.map(function (c) { return srow(c); }).join('') + '</div></section>';
    });
    if (!h) h = '<p class="empty">' + (q ? 'No session matches \u201c' + esc(filterText.trim()) + '\u201d.' : 'No sessions yet.') + '</p>';
    list.innerHTML = h;
    list.scrollTop = top;
    refocus(list, keep);
    updateJump();
  }
  // Projects collapse. The choice is kept per bot and project; the rows stay in the page, hidden, so the height can move.
  function setFold(k, shut) {
    if (!!folded[k] === shut) return;
    if (shut) folded[k] = true; else delete folded[k];
    saveFolded();
    var list = $('c2list'), sec = list && list.querySelector('.grp[data-k="' + k + '"]'), rowsEl = sec && sec.querySelector('.grows');
    var can = !!rowsEl && !!rowsEl.animate && doc.visibilityState === 'visible' && !reduce.matches;
    if (shut && can) {
      sec.querySelector('.gh').setAttribute('aria-expanded', 'false');
      rowsEl.style.overflow = 'hidden';
      rowsEl.animate([{ height: rowsEl.offsetHeight + 'px' }, { height: '0px' }], { duration: 180, easing: EASE }).onfinish = renderSess;
      return;
    }
    renderSess();
    var n = can && $('c2list').querySelector('.grp[data-k="' + k + '"] .grows');
    if (n && !shut) {
      n.style.overflow = 'hidden';
      n.animate([{ height: '0px' }, { height: n.offsetHeight + 'px' }], { duration: 180, easing: EASE }).onfinish = function () { n.style.overflow = ''; updateJump(); };
    }
  }
  function renderCol2(reveal) {
    var el = $('col2'), b = O.bot(M.bot);
    if (!O.hasSessions(b.id)) return;       // no column for this bot: what is there slides out as it is
    if (el.dataset.bot !== b.id) {
      el.dataset.bot = b.id; filterText = '';
      el.innerHTML = '<div class="c2in"><div class="c2grab only-phone"></div>' +
        '<div class="c2head">' + FACE(b.id, 28) + '<h2>' + esc(b.name) + '</h2>' +
        '<button class="ib" id="c2plus" data-act="newin" data-bot="' + b.id + '" data-project="" aria-label="New session in ' + esc(b.name) + '">' + IC('plus', 18) + '</button></div>' +
        '<div class="c2pin"><div id="bcslot"></div>' +
        '<label class="filter"' + (O.groups(b.id).length ? '' : ' hidden') + '>' + IC('filter', phone ? 16 : 14) +
        '<input id="filt" type="text" placeholder="Filter sessions" aria-label="Filter sessions" autocomplete="off" spellcheck="false"></label></div>' +
        '<div class="c2list" id="c2list"></div><button class="jump" id="jump" type="button" hidden></button></div>';
      $('c2list').addEventListener('scroll', updateJump, { passive: true });
    }
    var keep = focusKey(el);
    $('bcslot').innerHTML = bcRow(b);
    $('c2plus').title = plusTip(b.id, null);
    renderSess();
    refocus(el, keep);
    if (reveal) {
      var on = $('c2list').querySelector('.srow.on');
      if (on) {
        var lr = $('c2list').getBoundingClientRect(), r = on.getBoundingClientRect();
        if (r.top < lr.top + 30 || r.bottom > lr.bottom) { on.scrollIntoView({ block: 'center' }); updateJump(); }
      }
    }
  }
  // Activity below the fold is named at the bottom edge, so 41 quiet rows never hide a working session.
  function updateJump() {
    var list = $('c2list'), j = $('jump'); if (!list || !j) return;
    var lr = list.getBoundingClientRect(), found = null;
    if (!filterText && lr.height > 0) [].forEach.call(list.querySelectorAll('.grp'), function (g) {
      if (found) return;
      var act = g.querySelector('.grows[hidden]') ? g.querySelector('.gh .mk') : g.querySelector('.srow:not([data-mark="none"])');
      if (act && act.getBoundingClientRect().top > lr.bottom - 10) found = g;
    });
    if (!found) { j.hidden = true; return; }
    var kinds = {};
    [].forEach.call(found.querySelectorAll('.srow'), function (r) { kinds[r.dataset.mark] = 1; });
    j.innerHTML = '<span>' + esc(found.dataset.g) + '</span>' + (kinds.needs ? mk('needs') : '') + (kinds.work ? mk('work') : '') + (kinds.unread ? mk('unread') : '') + IC('arrow-down', 13);
    j.title = 'Go to ' + found.dataset.g;
    j.hidden = false;
    j.onclick = function () { list.scrollTo({ top: found.offsetTop - 2, behavior: reduce.matches ? 'auto' : 'smooth' }); };
  }

  // ---- archive (desktop): the button on an idle session row, the key E, a toast with Undo, and Ctrl/Cmd+Z
  function hideToast() { window.clearTimeout(toastT); $('toast').hidden = true; appEl.classList.remove('has-toast'); }
  function showToast(label, title, undo) {
    var t = $('toast'), r = $('col2').getBoundingClientRect(), fresh = t.hidden;
    t.innerHTML = '<span class="to-l">' + esc(label) + '</span><span class="to-t cut">' + esc(title) + '</span>' +
      (undo ? '<button class="lnk" data-act="unarch" title="Undo (' + modk('Z') + ')">Undo</button>' : '');
    t.style.left = ((r.width > 100 ? r.left : $('col1').getBoundingClientRect().right) + 8) + 'px';
    t.hidden = false; appEl.classList.add('has-toast');
    if (fresh) enter(t, RISE, 200);
    window.clearTimeout(toastT); toastT = window.setTimeout(hideToast, 5000);
  }
  function repaintLists() { syncCols(); renderCol1(); renderSess(); var c = cur(); if (c) renderHead(c); }
  function archive(id) {
    var c = conv(id); if (!c || c.kind !== 'session') return false;
    if (!canArch(c)) { showToast(O.whyNotArchive(id) || 'It cannot be archived', '', false); return false; }
    var list = $('c2list'), row = list && list.querySelector('.srow[data-conv="' + id + '"]'), wrap = row && row.parentNode;
    var focused = !!row && doc.activeElement === row, nextId = null, sib = wrap;
    while (sib && !nextId) { sib = sib.nextElementSibling; var a1 = sib && sib.querySelector && sib.querySelector('.srow'); if (a1) nextId = a1.dataset.conv; }
    sib = wrap;
    while (sib && !nextId) { sib = sib.previousElementSibling; var a2 = sib && sib.querySelector && sib.querySelector('.srow'); if (a2) nextId = a2.dataset.conv; }
    O.archive(id);
    archStack.push({ id: id, wasOpen: M.conv === id });
    function done() {
      if (M.conv === id) go(hashFor(O.bot(c.bot).chat)); else repaintLists();   // an archived session does not stay open
      if (focused && nextId) { var n = $('c2list').querySelector('.srow[data-conv="' + nextId + '"]'); if (n) n.focus({ preventScroll: true }); }
      showToast('Archived', c.title, true);
    }
    if (wrap && wrap.animate && doc.visibilityState === 'visible' && !reduce.matches) {
      wrap.style.overflow = 'hidden';
      wrap.animate([{ height: wrap.offsetHeight + 'px', opacity: 1 }, { height: '0px', opacity: 0 }], { duration: 180, easing: 'cubic-bezier(.22, 1, .36, 1)' }).onfinish = done;
    } else done();
    return true;
  }
  function unarchive() {
    var it = archStack.pop(); if (!it) return false;
    O.restore(it.id); hideToast();
    if (it.wasOpen && M.conv !== it.id) { go(hashFor(it.id)); return true; }
    repaintLists();
    var n = $('c2list') && $('c2list').querySelector('.srow[data-conv="' + it.id + '"]');
    if (n) { n.scrollIntoView({ block: 'nearest' }); enter(n.parentNode, RISE, 240); }
    return true;
  }

  // ---- chat header: title, the breadcrumb when column 2 is closed, the sessions button on the phone
  function renderHead(c) {
    var b = O.bot(c.bot), pr = c.project ? O.project(c.project) : null, bc = c.kind === 'botchat', draft = c.kind === 'draft';
    var has = O.hasSessions(c.bot), off = has && !!colChoice[c.bot];
    var e = elsewhere(c.bot, c.id, true), et = capText(e);
    // A bot without sessions has no sessions column, so it has no toggle either.
    var h = (has ? '<button class="ib tog" data-act="col2" aria-pressed="' + (!off) + '" aria-label="' + (off ? 'Show' : 'Hide') + ' the sessions of ' + esc(b.name) + '" title="' +
      (off ? 'Show sessions' : 'Hide sessions') + ' (' + modk('\\') + ')' + (off && et ? ' · ' + et : '') + '">' + IC('panel-left', 18) + '</button>' : '') +
      '<span class="hface' + (has ? '' : ' lone') + '">' + FACE(c.bot, 24) + '</span>';
    if (draft) {
      var place = O.placeLabel(c.bot, c.project);
      h += '<div class="ctitle"><h1 class="ct">New session</h1><button class="pchip" data-act="place" aria-haspopup="dialog" aria-label="Starts in ' + esc(place) + '. Change the place" title="Change the place">' +
        '<span class="cut">' + esc(place) + '</span>' + IC('chevron-down', 13) + '</button></div>';
    } else {
      var title, sub = '', crumbs = '';
      if (off) {
        title = bc ? 'Bot chat' : c.title;
        crumbs = '<span class="crumbs"><button class="crumb" data-act="col2open">' + esc(b.name) + '</button>' + IC('chevron-right', 13) +
          (pr ? '<button class="crumb" data-act="col2open" data-g="' + esc(pr.name) + '">' + esc(pr.name) + '</button>' + IC('chevron-right', 13) : '') + '</span>';
      } else { title = bc ? b.name : c.title; sub = bc ? 'Bot chat' : ''; }
      h += '<div class="ctitle">' + crumbs + '<h1 class="ct cut">' + esc(title) + '</h1>' + (sub ? '<span class="csub cut">' + esc(sub) + '</span>' : '') + '</div>';
    }
    // The only place that says this bot can have sessions.
    if (!has && bc) h += '<button class="btn btn-s newbtn" data-act="newin" data-bot="' + b.id + '" data-project="" title="New session in ' + esc(b.name) + ' (\u2318N)">' + IC('plus', 15) + 'New session</button>';
    $('chead').innerHTML = h;
  }

  // ---- transcript: his messages, replies, steers, voice notes, receipts. Nothing else.
  function blocksHtml(bl) {
    return bl.map(function (b) {
      if (b.p !== undefined) return b.p ? '<p>' + inline(b.p) + '</p>' : '';
      if (b.ul) return '<ul>' + b.ul.map(function (x) { return '<li>' + inline(x) + '</li>'; }).join('') + '</ul>';
      if (b.code) return '<pre><code>' + esc(b.code) + '</code></pre>';
      return '';
    }).join('');
  }
  function clock(s) { return Math.floor(s / 60) + ':' + (s % 60 < 10 ? '0' : '') + (s % 60); }
  function amp(i) { var a = Math.abs(Math.sin(i * 0.9) * Math.sin(i * 0.23 + 1.3)) * (0.6 + 0.4 * Math.sin(i * 0.07)); return Math.max(0.07, Math.min(1, 0.08 + a)); }
  function bodyHtml(r) { return blocksHtml(r.blocks) + (r.sim ? '<div class="simline"><span class="simtag">Simulated</span></div>' : ''); }
  function rowHtml(r, i, last) {
    var at = r.at ? '<time class="at">' + esc(r.at) + '</time>' : '';
    if (r.role === 'assistant') return '<div class="row bot" data-i="' + i + '"><div class="body">' + bodyHtml(r) + '</div>' + at + '</div>';
    if (r.role === 'receipt') return '<div class="row receipt" data-i="' + i + '">' + IC('check', 14) + '<span>' + esc(r.text) + ' · ' + esc(r.at) + '</span>' + (last ? '<button class="lnk" data-act="undo">Undo</button>' : '') + '</div>';
    var steer = r.role === 'steer' || r.steer ? '<span class="smark">' + IC('corner-down-right', 13) + 'Steer</span>' : '';
    var inner;
    if (r.role === 'voice') {
      var bars = ''; for (var k = 0; k < 26; k++) bars += '<i style="height:' + Math.round(3 + amp(k * 3 + 5) * 15) + 'px"></i>';
      inner = '<div class="bubble vnote" role="group" aria-label="Voice note, ' + clock(r.seconds) + '">' + IC('play', 14) + '<span class="vbars" aria-hidden="true">' + bars + '</span><span class="vsec">' + clock(r.seconds) + '</span></div>';
    } else inner = '<div class="bubble">' + r.blocks.map(function (b) { return inline(b.p || ''); }).join('<br>') + '</div>';
    return '<div class="row me' + (steer ? ' steer' : '') + '" data-i="' + i + '">' + at + steer + inner + '</div>';
  }
  // A bot chat without a sample transcript shows its last line (conv.preview) as the last reply, so the chat is never blank.
  function baseRows(c) {
    var t = O.transcript(c.id);
    return !t.length && c.kind === 'botchat' && c.preview ? [{ role: 'assistant', blocks: [{ p: c.preview }], at: c.at }] : t;
  }
  function rowsOf(c) { return baseRows(c).concat(loc(c.id).rows); }
  function statusHtml(t) {
    return '<button class="status" id="status" data-act="details" aria-haspopup="dialog" aria-expanded="false" title="Show the steps of this turn">' + mk('work', 'Working') +
      '<span>' + esc(t.status) + '</span><span class="el" id="el">' + fmtEl(t) + '</span>' + (t.sim ? '<span class="simtag">Simulated</span>' : '') + '</button>';
  }
  function renderTranscript(c) {
    var rows = rowsOf(c), base = baseRows(c).length, h = '', mark = -1, i;
    if (unreadOf(c)) for (i = 0; i < base; i++) if (rows[i].role === 'assistant') mark = i;
    for (i = 0; i < rows.length; i++) {
      if (i === mark) h += '<div class="newline" role="separator"><span>New</span></div>';
      h += rowHtml(rows[i], i, i === rows.length - 1);
    }
    var t = turnOf(c.id);
    if (t) h += statusHtml(t);
    if (!rows.length && !t) h = c.kind === 'draft' ? '<p class="blank">The session starts with your first message.</p>' : '';
    $('tr').innerHTML = h;
  }
  function scrollTail() { var s = $('scroll'); s.scrollTop = s.scrollHeight; }

  // ---- dock: the request card and the queue tray sit directly above the composer
  function reqHtml(rq) {
    var h = '<div class="req" role="group" aria-label="' + (rq.type === 'approval' ? 'Approval' : 'Question') + ' waiting for you"><div class="req-h">' + mk('needs', 'Needs you') + '<h2>' + esc(rq.title) + '</h2><span class="req-w">Waiting ' + esc(rq.waiting) + '</span></div>';
    if (rq.type === 'approval') {
      h += '<pre class="req-cmd">' + esc(rq.command) + '</pre><p class="req-why">' + esc(rq.reason) + '</p><div class="req-act">' +
        '<button class="btn btn-q" data-act="ans" data-i="0">' + esc(rq.actions[0]) + '</button><span class="grow"></span>' +
        '<button class="btn btn-s" data-act="ans" data-i="1">' + esc(rq.actions[1]) + '</button>' +
        '<button class="btn btn-p" data-act="ans" data-i="2">' + esc(rq.actions[2]) + '<kbd class="only-desk">' + (MAC ? '\u2318\u21b5' : 'Ctrl \u21b5') + '</kbd></button></div>';
    } else {
      h += '<div class="req-ch">' + rq.choices.map(function (ch, i) { return '<button class="btn btn-s" data-act="ans" data-i="' + i + '">' + esc(ch) + '</button>'; }).join('') + '</div>';
    }
    return h + '</div>';
  }
  function trayHtml(c) {
    var l = loc(c.id), q = queueOf(c.id);
    if (!q.length) return '';
    return '<div class="tray' + (l.held ? ' held' : '') + '" role="group" aria-label="' + (l.held ? 'Queue held' : 'Queued messages') + '"><span class="tray-l">' + IC(l.held ? 'pause' : 'list-plus', 15) + (l.held ? 'Queue held' : 'Queued') + '</span><div class="tray-items">' +
      q.map(function (m, i) {
        return '<div class="qi"><span class="qt cut">' + esc(m.text) + '</span>' +
          '<button class="ib" data-act="qedit" data-i="' + i + '" title="Edit" aria-label="Edit the queued message">' + IC('pencil', 15) + '</button>' +
          '<button class="ib" data-act="qdel" data-i="' + i + '" title="Remove" aria-label="Remove the queued message">' + IC('trash-2', 15) + '</button></div>';
      }).join('') + '</div>' + (l.held ? '<button class="btn btn-s" data-act="resume">Resume</button>' : '') + '</div>';
  }
  function renderDock(c) {
    var rq = reqOf(c.id);
    $('dock').innerHTML = rq ? reqHtml(rq) : '';
    $('tray').innerHTML = trayHtml(c);
  }

  // ---- composer
  function grow(ta) { ta.style.height = 'auto'; ta.style.height = Math.min(ta.scrollHeight, 180) + 'px'; }
  function renderComposer(c) {
    var w = $('compw'), old = $('ta');
    if (old && w.dataset.conv) loc(w.dataset.conv).draft = old.value;
    w.dataset.conv = c.id;
    stopVoice();
    if (M.voice) {
      var bars = ''; for (var i = 0; i < 210; i++) bars += '<i></i>';
      w.innerHTML = '<div class="composer is-voice" role="group" aria-label="Voice note, recording"><div class="vrow">' +
        '<button class="ib" data-act="vdiscard" title="Discard" aria-label="Discard the voice note">' + IC('trash-2', 17) + '</button>' +
        '<i class="vdot"></i><span class="vtime" id="vtime">0:07</span><span class="vlabel">Recording</span><span class="grow"></span>' +
        '<button class="send" data-act="vsend" title="Send the voice note" aria-label="Send the voice note"><span class="send-c">' + IC('arrow-up', 17, 2) + '</span></button></div>' +
        '<div class="wave" id="wave" aria-hidden="true">' + bars + '</div></div>';
      startVoice();
      return;
    }
    w.innerHTML = '<div class="composer"><textarea id="ta" rows="1" aria-label="Message"></textarea><div class="crow">' +
      '<button class="ib" data-act="attach" title="Attach a file" aria-label="Attach a file">' + IC('paperclip', 17) + '</button>' +
      '<button class="ib" data-act="mic" title="Record a voice note" aria-label="Record a voice note">' + IC('mic', 17) + '</button>' +
      '<button class="chip" id="chip" data-act="model" aria-haspopup="dialog" aria-expanded="false" title="Model and effort"><span class="cut" id="chipt"></span>' + IC('chevron-down', 13) + '</button>' +
      '<span class="grow"></span><span class="khint only-desk" id="khint"></span>' +
      '<button class="qbtn" id="qbtn" data-act="queue" title="Send after this turn" hidden>' + IC('list-plus', 15) + '<span>Queue</span></button>' +
      '<button class="send" id="send" data-act="send"><span class="send-c" id="sendc"></span></button></div></div>';
    var ta = $('ta'); ta.value = loc(c.id).draft || ''; grow(ta);
  }
  function syncComposer(c) {
    var ta = $('ta'); if (!ta) return;
    var l = loc(c.id), t = turnOf(c.id), rq = reqOf(c.id), has = ta.value.trim().length > 0, name = O.bot(c.bot).name;
    var question = !!rq && rq.type === 'question';
    ta.placeholder = question ? 'Another answer' : t ? 'Steer ' + name + ' while it works' : 'Message ' + name;
    $('chipt').textContent = (l.model || c.model) + ' · ' + (l.effort || c.effort);
    var qb = $('qbtn'); qb.hidden = !t; qb.disabled = !has;
    var mode = t && !has && !l.editQ ? 'stop' : 'send', send = $('send');
    if (send.dataset.mode !== mode) {
      send.dataset.mode = mode; send.classList.toggle('stop', mode === 'stop');
      $('sendc').innerHTML = mode === 'stop' ? IC('square', 12, 2) : IC('arrow-up', 17, 2);
    }
    send.disabled = mode === 'send' && !has;
    var label = mode === 'stop' ? 'Stop' : l.editQ ? 'Save to the queue' : question ? 'Answer' : t ? 'Steer' : 'Send';
    send.setAttribute('aria-label', label); send.title = label + (mode === 'send' ? ' (\u21b5)' : '');
    $('khint').textContent = l.editQ ? 'Editing the queued message · \u21b5 saves it' : t && has ? '\u21b5 steer · ' + (MAC ? '\u2318\u21b5' : 'Ctrl \u21b5') + ' queue' : '';
  }
  function paintWave() { var w = $('wave'); if (!w) return; var b = w.children, n = b.length; for (var i = 0; i < n; i++) b[i].style.transform = 'scaleY(' + amp(i + vPhase).toFixed(3) + ')'; }
  function startVoice() {
    vStart = Date.now() - 7000; vPhase = 0; paintWave();
    vTimer = window.setInterval(function () {
      vPhase++; paintWave();
      var v = $('vtime'); if (v) v.textContent = clock(Math.floor((Date.now() - vStart) / 1000));
    }, 110);
  }
  function stopVoice() { if (vTimer) { window.clearInterval(vTimer); vTimer = null; } }

  // ---- the turn: steer, queue, stop. Sample behaviour, marked "Simulated".
  function riseLast(n) { var rows = $('tr').querySelectorAll('.row'); for (var i = Math.max(0, rows.length - n); i < rows.length; i++) enter(rows[i], RISE, 240); }
  function stream(c, row, full) {
    var words = full.split(' '), n = 0, l = loc(c.id);
    if (l.timer) window.clearInterval(l.timer);
    l.timer = window.setInterval(function () {
      n++; row.blocks[0].p = words.slice(0, n).join(' ');
      if (M.conv === c.id) {
        var idx = baseRows(c).length + l.rows.indexOf(row), el = $('tr').querySelector('.row.bot[data-i="' + idx + '"] .body');
        if (el) { el.innerHTML = bodyHtml(row); scrollTail(); }
      }
      if (n >= words.length) { window.clearInterval(l.timer); l.timer = null; }
    }, 70);
  }
  function steer(c, text, seconds) {
    var l = loc(c.id), t = turnOf(c.id);
    l.rows.push(seconds ? { role: 'voice', steer: true, seconds: seconds, blocks: [], at: NOW } : { role: 'steer', blocks: [{ p: text }], at: NOW });
    var row = { role: 'assistant', blocks: [{ p: '' }], sim: true, at: NOW };
    l.rows.push(row);                       // all later text goes into this new bubble, below the steer
    refresh(); riseLast(2);
    stream(c, row, 'Understood. ' + (t.sim ? 'I apply it from here.' : 'I apply it and keep ' + lower(t.status) + '.'));
  }
  function send() {
    var c = cur(), ta = $('ta'); if (!c || !ta) return;
    var l = loc(c.id), t = turnOf(c.id), rq = reqOf(c.id), text = ta.value.trim();
    if (!text) { if (t && !l.editQ) stop(c); return; }
    ta.value = ''; grow(ta); l.draft = '';
    if (c.kind === 'draft') { startSession(c, text); return; }
    if (l.editQ) { l.editQ = false; queueOf(c.id).push({ text: text }); renderDock(c); syncComposer(c); return; }
    if (rq && rq.type === 'question') { answer(c, 'Answered: ' + text, 'Continuing'); return; }
    if (t) { steer(c, text); return; }
    l.rows.push({ role: 'user', blocks: [{ p: text }], at: NOW });
    if (!rq) l.turn = { status: 'Starting', t0: Date.now(), at: NOW };
    refresh(); riseLast(1);
  }
  // The first message of a draft creates the session. The draft leaves the history: Back does not return to it.
  function startSession(c, text, seconds) {
    var l = loc(c.id), id = O.createSession(c.bot, c.project, text, l.model || c.model, l.effort || c.effort);
    loc(id).t0 = Date.now();
    if (seconds) { O.transcript(id).length = 0; loc(id).rows.push({ role: 'voice', seconds: seconds, blocks: [], at: NOW }); }
    var k = gkey(c.bot, c.project);
    if (folded[k]) { delete folded[k]; saveFolded(); }   // a collapsed project opens for its new session
    go(hashFor(id), true);
  }
  function leaveDraft() {
    var st = window.history.state, c = cur();
    if (st && st.depth > 0 && st.prev) window.history.back(); else go(hashFor(O.bot(c.bot).chat), true);
  }
  function queue() {
    var c = cur(), ta = $('ta'); if (!c || !ta) return;
    var text = ta.value.trim(); if (!text || !turnOf(c.id)) return;
    queueOf(c.id).push({ text: text }); loc(c.id).editQ = false;
    ta.value = ''; grow(ta); renderDock(c); syncComposer(c);
    var qi = $('tray').querySelectorAll('.qi'); enter(qi[qi.length - 1], RISE, 220);
  }
  function stop(c) {
    var l = loc(c.id);
    if (l.timer) { window.clearInterval(l.timer); l.timer = null; }
    l.turn = null; l.stopped = true;
    if (queueOf(c.id).length) l.held = true;   // nothing queued is sent after a stop until he says so
    refresh();
  }
  function resume(c) {
    var l = loc(c.id), m = queueOf(c.id).shift();
    l.held = false;
    if (m) { l.rows.push({ role: 'user', blocks: [{ p: m.text }], at: NOW }); l.turn = { status: 'Starting', t0: Date.now(), at: NOW }; }
    refresh(); riseLast(1);
  }
  function answer(c, text, status) {
    var l = loc(c.id);
    l.answer = true; l.rows.push({ role: 'receipt', text: text, at: NOW });
    l.turn = { status: status, t0: Date.now(), at: NOW };
    refresh(); riseLast(1);
  }
  function answerIdx(i) {
    var c = cur(), rq = c && reqOf(c.id); if (!rq) return;
    if (rq.type === 'approval') answer(c, ['Denied', 'Allowed in this session', 'Allowed once'][i], i === 0 ? 'Continuing without the command' : 'Running the command');
    else answer(c, 'Answered: ' + rq.choices[i], 'Continuing');
  }
  function undo() {
    var c = cur(), l = c && loc(c.id); if (!l || !l.rows.length || l.rows[l.rows.length - 1].role !== 'receipt') return;
    l.rows.pop(); l.answer = false; l.turn = null; refresh();
  }

  // ---- popovers: the steps of the turn, the model picker
  function stepsHtml(c) {
    var t = turnOf(c.id);
    return '<div class="pop-h">Steps in this turn</div><ol class="steps">' + t.steps.map(function (s, i) {
      var now = i === t.steps.length - 1;
      return '<li' + (now ? ' class="cur"' : '') + '><time>' + esc(s.at) + '</time><span>' + esc(s.text) + '</span>' + (now ? mk('work', 'Working') : '') + '</li>';
    }).join('') + '</ol>';
  }
  // The model picker: a search field, the list, and the effort row. Only the list scrolls.
  function modelRows(c) {
    var l = loc(c.id), cm = l.model || c.model, r = O.searchModels(mQuery);
    mItems = [];
    function row(m) {
      var i = mItems.length; mItems.push(m.name);
      return '<button class="pm' + (i === mSel ? ' sel' : '') + '" role="option" aria-selected="' + (m.name === cm) + '" data-act="pickmodel" data-v="' + esc(m.name) + '" data-mi="' + i + '">' +
        '<span class="pmn cut">' + esc(m.name) + '</span><span class="by">' + (r.flat || i < r.recent.length ? esc(m.by) : '') + '</span>' + IC('check', 16, 2) + '</button>';
    }
    if (r.flat) return r.flat.length ? r.flat.map(row).join('') : '<p class="empty">No model matches \u201c' + esc(mQuery.trim()) + '\u201d</p>';
    return '<div class="pm-h">Recent</div>' + r.recent.map(row).join('') + r.groups.map(function (g) { return '<div class="pm-h">' + esc(g.by) + '</div>' + g.models.map(row).join(''); }).join('');
  }
  function effortHtml(c) {
    var ce = loc(c.id).effort || c.effort;
    return '<span>Effort</span><div class="seg" role="group" aria-label="Effort">' + O.efforts.map(function (e) {
      return '<button aria-pressed="' + (e === ce) + '" data-act="effort" data-v="' + e + '">' + e + '</button>';
    }).join('') + '</div>';
  }
  function modelHtml(c) {
    return '<label class="pm-search">' + IC('search', 15) + '<input id="mq" type="text" placeholder="Search models" aria-label="Search models" autocomplete="off" spellcheck="false" value="' + esc(mQuery) + '"></label>' +
      '<div class="pm-list" id="pmlist" role="listbox" aria-label="Models">' + modelRows(c) + '</div><div class="effort" id="effort">' + effortHtml(c) + '</div>';
  }
  function setModelQuery(q) {
    var c = cur(); mQuery = q; mSel = q.trim() ? 0 : -1;
    if (c && $('pmlist')) { $('pmlist').innerHTML = modelRows(c); $('pmlist').scrollTop = 0; }
  }
  function paintModelSel() {
    [].forEach.call($('pmlist').querySelectorAll('.pm'), function (r) {
      var on = +r.dataset.mi === mSel; r.classList.toggle('sel', on);
      if (on) r.scrollIntoView({ block: 'nearest' });
    });
  }
  function pickModel(name) {
    var c = cur(); if (!c) return;
    loc(c.id).model = name; syncComposer(c); closeOverlay(['details', 'model', 'mq']);
  }
  function placePop() {
    var p = $('pop'), kind = p.dataset.kind;
    p.style.left = p.style.top = p.style.bottom = '';
    if (phone || !kind) return;
    var a = $(kind === 'steps' ? 'status' : 'chip'); if (!a) return;
    var r = a.getBoundingClientRect(), above = r.top - p.offsetHeight - 8 > 56;
    p.style.left = Math.max(12, Math.min(r.left, window.innerWidth - p.offsetWidth - 12)) + 'px';
    if (above) { p.style.bottom = (window.innerHeight - r.top + 6) + 'px'; p.style.transformOrigin = '0 100%'; }
    else { p.style.top = (r.bottom + 6) + 'px'; p.style.transformOrigin = '0 0'; }
  }
  function renderPop() {
    var p = $('pop'), c = cur();
    var kind = c && M.details && turnOf(c.id) ? 'steps' : c && M.model && !M.voice ? 'model' : '';
    appEl.classList.toggle('has-pop', !!kind);
    var st = $('status'); if (st) st.setAttribute('aria-expanded', String(kind === 'steps'));
    var chip = $('chip'); if (chip) chip.setAttribute('aria-expanded', String(kind === 'model'));
    var fresh = p.dataset.kind !== kind;
    p.dataset.kind = kind;
    if (!kind) { p.hidden = true; p.innerHTML = ''; return; }
    if (kind === 'model' && !fresh && $('pmlist')) { $('pmlist').innerHTML = modelRows(c); $('effort').innerHTML = effortHtml(c); placePop(); return; }   // the field keeps its text
    if (kind === 'model') { mQuery = M.mq || ''; mSel = mQuery.trim() ? 0 : -1; }
    p.innerHTML = '<div class="pop-grab"></div>' + (kind === 'steps' ? stepsHtml(c) : modelHtml(c));
    p.setAttribute('role', 'dialog'); p.setAttribute('aria-label', kind === 'steps' ? 'Steps in this turn' : 'Model and effort');
    p.hidden = false;
    placePop();
    if (fresh) enter(p, [{ opacity: 0, transform: 'scale(.97)' }, { opacity: 1, transform: 'none' }], 150);
    if (kind === 'model') { var mi = $('mq'); mi.focus({ preventScroll: true }); mi.setSelectionRange(mi.value.length, mi.value.length); }
  }

  // ---- finder
  // The finder also starts sessions: a group "New session" for a query that matches a place, and a mode that
  // shows only places (the rail "+", and the chip of a draft). One pick gives the bot and the project together.
  function placeRow(p, text, plus) {
    var i = fItems.length; fItems.push({ place: p });
    return '<button class="f-row f-place' + (i === fSel ? ' sel' : '') + '" role="option" aria-selected="' + (i === fSel) + '" data-fi="' + i + '">' +
      (plus ? '<span class="f-plus">' + IC('plus', 13) + '</span>' : '') + FACE(p.bot, 20) +
      '<span class="f-t cut">' + esc(text) + '</span>' + (p.sub ? '<span class="f-p cut">' + esc(p.sub) + '</span>' : '') + '</button>';
  }
  function finderResults() {
    var q = $('fq').value, h = '';
    fItems = [];
    if (M.places) {
      var ps = O.places(q);
      if (!q.trim()) {
        h = '<div class="f-h">Recent</div>' + ps.filter(function (p) { return p.recent; }).map(function (p) { return placeRow(p, p.label); }).join('') +
          '<div class="f-h">All places</div>' + ps.filter(function (p) { return !p.recent; }).map(function (p) { return placeRow(p, p.label); }).join('');
      } else h = ps.length ? ps.map(function (p) { return placeRow(p, p.label); }).join('') : '<p class="empty">No place matches \u201c' + esc(q.trim()) + '\u201d.</p>';
      $('flist').innerHTML = h;
      return;
    }
    var r = O.search(q);
    function row(c) {
      var i = fItems.length, bc = c.kind === 'botchat'; fItems.push({ conv: c.id });
      return '<button class="f-row' + (i === fSel ? ' sel' : '') + '" role="option" aria-selected="' + (i === fSel) + '" data-fi="' + i + '">' + mk(markOf(c), MARKL[markOf(c)]) + FACE(c.bot, 20) +
        '<span class="f-t cut">' + esc(bc ? O.bot(c.bot).name : c.title) + '</span><span class="f-p cut">' + esc(bc ? 'Bot chat' : O.path(c)) + '</span><span class="f-at">' + esc(c.at) + '</span></button>';
    }
    if (r.botchats.length) h += '<div class="f-h">Bot chats</div>' + r.botchats.map(row).join('');
    if (r.sessions.length) h += '<div class="f-h">Sessions</div>' + r.sessions.map(row).join('');
    var pl = q.trim() ? O.places(q).slice(0, 3) : [];
    if (pl.length) h += '<div class="f-h">New session</div>' + pl.map(function (p) { return placeRow(p, 'New session in ' + p.label, true); }).join('');
    if (r.more.length) h += '<div class="f-h">More</div>' + r.more.map(function (m) {
      var bn = String(m.where).split(' \u203a ')[0], bb = O.bots.filter(function (x) { return x.name === bn; })[0];
      return '<div class="f-row f-more" aria-disabled="true">' + mk('none') + (bb ? FACE(bb.id, 20) : '') + '<span class="f-t cut">' + esc(m.title) + '</span><span class="f-p cut">' + esc(m.where) + '</span><span class="f-why">' + esc(m.why) + '</span><span class="f-at">' + esc(m.at) + '</span></div>';
    }).join('');
    if (!h) h = '<p class="empty">Nothing matches \u201c' + esc(q.trim()) + '\u201d.</p>';
    $('flist').innerHTML = h;
  }
  function paintSel(scroll) {
    [].forEach.call($('flist').querySelectorAll('.f-row[data-fi]'), function (r) {
      var on = +r.dataset.fi === fSel;
      r.classList.toggle('sel', on); r.setAttribute('aria-selected', String(on));
      if (on && scroll) r.scrollIntoView({ block: 'nearest' });
    });
  }
  function renderFinder() {
    var f = $('finder'), mode = M.places ? 'places' : 'find';
    if (!M.finder) { if (f.classList.contains('open')) { f.classList.remove('open'); f.innerHTML = ''; f.dataset.mode = ''; } return; }
    if (!f.classList.contains('open') || f.dataset.mode !== mode) {
      var ph = M.places ? 'New session in\u2026' : 'Search bot chats and sessions';
      f.innerHTML = '<div class="finder-bg" data-act="finder-close"></div><div class="finder-p" role="dialog" aria-modal="true" aria-label="' + (M.places ? 'New session: pick a place' : 'Search') + '">' +
        '<div class="f-in"><span>' + IC(M.places ? 'plus' : 'search', 17) + '</span>' +
        '<input id="fq" type="text" placeholder="' + ph + '" aria-label="' + ph + '" autocomplete="off" spellcheck="false">' +
        '<kbd>Esc</kbd></div><div class="f-list" id="flist" role="listbox" aria-label="Results"></div>' +
        '<div class="f-foot"><span><kbd>\u2191</kbd><kbd>\u2193</kbd>move</span><span><kbd>\u21b5</kbd>' + (M.places ? 'start here' : 'open') + '</span><span><kbd>Esc</kbd>close</span></div></div>';
      f.classList.add('open'); f.dataset.mode = mode;
      $('fq').value = M.q; fSel = 0;
      finderResults();
    }
    var inp = $('fq');
    if (doc.activeElement !== inp) { inp.focus({ preventScroll: true }); inp.setSelectionRange(inp.value.length, inp.value.length); }
  }
  function openFromFinder(i) {
    var it = fItems[i]; if (!it) return;
    var st = window.history.state, target;
    if (it.place) {
      var from = placeFrom, ta = $('ta'), nid = draftId(it.place.bot, it.place.project);
      target = draftHash(it.place.bot, it.place.project); placeFrom = null;
      if (from && from !== nid && ta) { loc(nid).draft = ta.value; loc(from).draft = ''; ta.value = ''; }   // the text moves with the place
      if (from && st && st.depth > 0 && st.prev === hashFor(from)) {
        if (target !== st.prev) pendingRep = target;
        window.history.back(); return;
      }
    } else target = hashFor(it.conv);
    if (st && st.depth > 0 && st.prev === target) window.history.back(); else go(target, true);   // the finder never stays on the stack
  }

  // ------------------------------------------------------------------ input
  function toggleCol2(open) {
    if (!O.hasSessions(M.bot)) return;
    colChoice[M.bot] = open === undefined ? !colChoice[M.bot] : !open;
    syncCols();
    var c = cur(); if (c) renderHead(c);
    updateJump();
  }
  function act(name, el, ev) {
    var c = cur(), l = c && loc(c.id), i = +el.dataset.i, ta = $('ta');
    switch (name) {
      case 'finder': go('#finder'); break;
      case 'finder-close': closeFinder(); break;
      case 'up': up(); break;
      case 'col2': toggleCol2(); break;
      case 'bots': setBots(botsMode === 'rail' ? 'list' : 'rail', true); break;
      case 'needs':
        if (needsOpen === 'pin') closeNeeds();
        else { needsOpen = null; openNeeds('pin'); if (ev && ev.detail === 0) { var fr0 = $('npanel').querySelector('.nrow'); if (fr0) fr0.focus(); } }
        break;
      case 'arch': archive(el.dataset.id); break;
      case 'unarch': unarchive(); break;
      case 'col2open':
        toggleCol2(true);
        if (el.dataset.g && $('c2list')) { var g = $('c2list').querySelector('.grp[data-g="' + el.dataset.g + '"]'); if (g) $('c2list').scrollTop = g.offsetTop - 2; }
        break;
      case 'sheet': go(setP(curHash(), 'sessions', '1')); break;
      case 'homesheet': openSheetFromHome(el.dataset.bot); break;
      case 'newin': go(draftHash(el.dataset.bot, el.dataset.project || null)); break;
      case 'places': placeFrom = null; go('#places'); break;
      case 'place': placeFrom = c ? c.id : null; go('#places'); break;
      case 'fold': if (!filterText.trim()) setFold(el.dataset.k, el.getAttribute('aria-expanded') === 'true'); break;
      case 'scrim': if (M.details || M.model) closeOverlay(['details', 'model', 'mq']); else if (M.sheet) closeSheet(); break;
      case 'details': if (M.details) closeOverlay(['details']); else go(setP(dropP(curHash(), ['model', 'mq']), 'details', '1')); break;
      case 'model': if (M.model) closeOverlay(['model', 'mq']); else go(setP(dropP(curHash(), ['details']), 'model', '1')); break;
      case 'pickmodel': pickModel(el.dataset.v); break;
      case 'effort': l.effort = el.dataset.v; syncComposer(c); $('effort').innerHTML = effortHtml(c); break;
      case 'mic': go(setP(dropP(curHash(), ['details', 'model', 'mq']), 'voice', '1')); break;
      case 'vdiscard': closeOverlay(['voice']); break;
      case 'vsend':
        var secs = Math.max(1, Math.floor((Date.now() - vStart) / 1000));
        if (c.kind === 'draft') { startSession(c, '', secs); break; }
        if (turnOf(c.id)) steer(c, '', secs);
        else { l.rows.push({ role: 'voice', seconds: secs, blocks: [], at: NOW }); if (!reqOf(c.id)) l.turn = { status: 'Starting', t0: Date.now(), at: NOW }; }
        closeOverlay(['voice']);
        break;
      case 'send': send(); break;
      case 'queue': queue(); break;
      case 'qedit':
        var m = queueOf(c.id).splice(i, 1)[0];
        if (m && ta) { ta.value = m.text; l.editQ = true; grow(ta); renderDock(c); syncComposer(c); ta.focus(); }
        break;
      case 'qdel': queueOf(c.id).splice(i, 1); if (!queueOf(c.id).length) l.held = false; renderDock(c); break;
      case 'resume': resume(c); break;
      case 'ans': answerIdx(i); break;
      case 'undo': undo(); break;
    }
  }
  doc.addEventListener('click', function (e) {
    var t = e.target, a = t.closest('[data-act]');
    if (needsOpen && !t.closest('.needbtn') && (t.closest('.npanel a') || !t.closest('.npanel'))) closeNeeds();
    var br = t.closest('.brow'); if (br) { cardMuted = br.dataset.bot; hideCard(); }   // he acted: the card steps aside
    if (a) { act(a.dataset.act, a, e); return; }
    var row = t.closest('a.navrow');
    if (row && phone && row.closest('.col2')) { e.preventDefault(); pickFromSheet(row.dataset.conv); return; }
    var fr = t.closest('.f-row[data-fi]');
    if (fr) { openFromFinder(+fr.dataset.fi); return; }
    var r = t.closest('.tr .row');
    if (r && phone) r.classList.toggle('tap');   // times show on tap
  });
  doc.addEventListener('input', function (e) {
    var t = e.target;
    if (t.id === 'filt') { filterText = t.value; renderSess(); $('c2list').scrollTop = 0; updateJump(); }
    else if (t.id === 'fq') { fSel = 0; finderResults(); }
    else if (t.id === 'mq') setModelQuery(t.value);
    else if (t.id === 'ta') { grow(t); var c = cur(); if (c) syncComposer(c); }
  });
  doc.addEventListener('mousemove', function (e) {
    var fr = e.target.closest && e.target.closest('.f-row[data-fi]');
    if (fr && +fr.dataset.fi !== fSel) { fSel = +fr.dataset.fi; paintSel(false); }
  });

  function listKey(e) {
    var t = e.target, k = e.key;
    var isRow = t.classList && t.classList.contains('navrow'), isHead = t.classList && t.classList.contains('gh'), isFilt = t.id === 'filt';
    if (isHead && (k === 'ArrowLeft' || k === 'ArrowRight')) {   // on a project header: left collapses, right opens
      e.preventDefault(); if (!filterText.trim()) setFold(t.dataset.k, k === 'ArrowLeft'); return;
    }
    if (!isRow && !isHead && !(isFilt && k === 'ArrowDown')) return;
    var scope = t.closest('.col1, .col2, .npanel'); if (!scope) return;
    if ((k === 'ArrowLeft' || k === 'ArrowRight') && scope.id === 'npanel') return;
    if (k === 'ArrowLeft' || k === 'ArrowRight') {
      var other = $(k === 'ArrowRight' ? 'col2' : 'col1');
      if (other === scope || (k === 'ArrowRight' && colOff())) return;
      var n = other.querySelector('a.navrow.on') || other.querySelector('a.navrow');
      if (n) { e.preventDefault(); n.focus(); }
      return;
    }
    var rows = [].filter.call(scope.querySelectorAll('a.navrow, .gh'), function (r) { return r.getClientRects().length > 0; }), j;
    if (isFilt) {                           // from the filter: the first session, or the first header when all are collapsed
      j = -1;
      rows.forEach(function (r, i) { if (j < 0 && r.classList.contains('srow') && !r.classList.contains('bcrow')) j = i; });
      if (j < 0) rows.forEach(function (r, i) { if (j < 0 && r.classList.contains('gh')) j = i; });
    } else j = rows.indexOf(t) + (k === 'ArrowDown' ? 1 : -1);
    if (rows[j]) { e.preventDefault(); rows[j].focus(); }
  }
  doc.addEventListener('keydown', function (e) {
    var mod = e.metaKey || e.ctrlKey, k = e.key, t = e.target;
    var inField = t && (t.tagName === 'TEXTAREA' || t.tagName === 'INPUT');
    if (mod && (k === 'k' || k === 'K')) { e.preventDefault(); if (M.finder) closeFinder(); else go('#finder'); return; }
    if (M.finder) {
      if (k === 'Escape') { e.preventDefault(); closeFinder(); }
      else if (k === 'ArrowDown' || k === 'ArrowUp') { e.preventDefault(); if (fItems.length) { fSel = Math.max(0, Math.min(fItems.length - 1, fSel + (k === 'ArrowDown' ? 1 : -1))); paintSel(true); } }
      else if (k === 'Enter') { e.preventDefault(); openFromFinder(fSel); }
      return;
    }
    if (t.id === 'mq') {                    // the model picker: arrows move, Enter picks and closes, Esc clears and then closes
      if (k === 'ArrowDown' || k === 'ArrowUp') { e.preventDefault(); if (mItems.length) { mSel = Math.max(0, Math.min(mItems.length - 1, mSel + (k === 'ArrowDown' ? 1 : -1))); paintModelSel(); } return; }
      if (k === 'Enter') { e.preventDefault(); if (mItems[mSel]) pickModel(mItems[mSel]); return; }
      if (k === 'Escape') { e.preventDefault(); if (t.value) { t.value = ''; setModelQuery(''); } else closeOverlay(['details', 'model', 'mq']); return; }
    }
    // The browser owns Cmd+N and Ctrl+N, so the mock binds Alt+N and Alt+Shift+N.
    if (e.altKey && !mod && e.code === 'KeyN') {
      e.preventDefault();
      if (e.shiftKey) { placeFrom = null; go('#places'); } else { var cn = cur(); if (cn) go(draftHash(cn.bot, cn.project)); }
      return;
    }
    if (mod && (k === '\\' || e.code === 'Backslash')) { e.preventDefault(); toggleCol2(); return; }
    if (mod && !e.shiftKey && (k === 'b' || k === 'B')) { e.preventDefault(); setBots(botsMode === 'rail' ? 'list' : 'rail', true); return; }
    if (mod && !e.shiftKey && (k === 'z' || k === 'Z') && archStack.length && (!$('toast').hidden || !inField)) { e.preventDefault(); unarchive(); return; }
    if ((mod || e.altKey) && /^Digit[1-8]$/.test(e.code || '')) { e.preventDefault(); go(hashFor(O.bots[+e.code.slice(5) - 1].chat)); return; }
    var c = cur();
    if (mod && k === 'Enter' && c) {
      var rq = reqOf(c.id);
      if (rq && rq.type === 'approval') { e.preventDefault(); answerIdx(2); return; }
      if (t.id === 'ta' && turnOf(c.id)) { e.preventDefault(); queue(); return; }
    }
    if (!mod && !e.altKey && (k === 'e' || k === 'E') && !inField) {   // E archives the focused session row, or the open session
      var isRow = t.classList && t.classList.contains('navrow');
      var sid = isRow ? (t.classList.contains('srow') && !t.classList.contains('bcrow') ? t.dataset.conv : null) : (c && c.kind === 'session' && !c.fresh ? c.id : null);
      if (sid) { e.preventDefault(); archive(sid); return; }
      if (isRow) return;
    }
    if (k === 'Escape') {
      if (needsOpen) { closeNeeds(); var nb0 = $('col1').querySelector('.needbtn'); if (nb0 && t.closest && t.closest('.npanel')) nb0.focus(); return; }
      if (M.details || M.model) closeOverlay(['details', 'model', 'mq']);
      else if (M.voice) closeOverlay(['voice']);
      else if (t.id === 'filt' && t.value) { t.value = ''; filterText = ''; renderSess(); }
      else if (c && c.kind === 'draft' && !($('ta') && $('ta').value.trim())) leaveDraft();   // an empty draft: back to where he was
      else if (inField) t.blur();
      return;
    }
    if (t.id === 'ta' && k === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(); return; }
    if (k.indexOf('Arrow') === 0) { listKey(e); return; }
    if (!phone && !inField && !mod && !e.altKey && k.length === 1 && k !== ' ' && $('ta') && !M.sheet) $('ta').focus();   // type anywhere
  });

  $('scroll').addEventListener('scroll', function () { if ($('pop').dataset.kind === 'steps') placePop(); }, { passive: true });
  window.addEventListener('resize', function () { placePop(); updateJump(); hideCard(); closeNeeds(); });
  window.setInterval(function () {
    var el = $('el'), c = cur(), t = c && turnOf(c.id);
    if (el && t) el.textContent = fmtEl(t);
  }, 1000);
  function relayout() { if (mq.matches) window.location.replace('../a/index.html' + window.location.hash); }
  if (mq.addEventListener) mq.addEventListener('change', relayout); else mq.addListener(relayout);
  window.addEventListener('hashchange', route);
  // The tail must stay in view when the typeface arrives after the first paint and the text grows.
  function settle() { if (cur() && !M.finder) scrollTail(); updateJump(); placePop(); }
  if (doc.fonts && doc.fonts.ready) doc.fonts.ready.then(settle);
  window.addEventListener('load', settle);

  window.__ortzi = { view: function () { return M.view; }, conv: function () { return M.conv; } };
  $('clock').textContent = NOW;
  route();
})();
