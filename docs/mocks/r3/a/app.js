/* Ortzi mocks · round 3 · the phone app (the tree). At 700 px or wider index.html sends the browser to ../b/.
   Ortzi mocks · direction A "One tree". Mock code: all content comes from ORTZI (shared/data.js). */
(function () {
  'use strict';
  if (window.innerWidth >= 700) return;   // round 3: the desktop layout lives in ../b/ (index.html already redirects)
  var O = window.ORTZI, IC = window.ICON, doc = document, body = doc.body;
  var navEl = doc.getElementById('nav'), mainEl = doc.getElementById('main'), layer = doc.getElementById('layer'), pushEl = doc.getElementById('push');
  var NOW = O.now.slice(11, 16);
  var mq = window.matchMedia('(max-width: 700px)');
  var EASE = 'cubic-bezier(.22, 1, .36, 1)';
  var SIM_REPLY = 'Understood. I take that into account from here and continue with the same plan.';
  var RECEIPTS = ['Denied', 'Allowed for this session', 'Allowed once'];
  var VIEWS = { home: 1, chat: 1, approval: 1, question: 1, finder: 1, push: 1, c: 1, 'new': 1, bot: 1, places: 1 };

  function phone() { return mq.matches; }
  function $(s, r) { return (r || doc).querySelector(s); }
  function $$(s, r) { return Array.prototype.slice.call((r || doc).querySelectorAll(s)); }
  function esc(s) { return String(s == null ? '' : s).replace(/[&<>"]/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]; }); }
  function inl(s) { return esc(s).replace(/`([^`]+)`/g, '<code class="in">$1</code>'); }
  function pathHtml(text) { return String(text).split(' › ').map(function (p) { return '<span>' + esc(p) + '</span>'; }).join(IC('chevron-right', 12)); }
  function pad(n) { return (n < 10 ? '0' : '') + n; }
  function parseSec(s) { var m = /(?:(\d+)m\s*)?(\d+)s/.exec(s || ''); return m ? (+(m[1] || 0)) * 60 + (+m[2]) : 0; }
  function fmtSec(n) { var m = Math.floor(n / 60), s = n % 60; return m ? m + 'm ' + pad(s) + 's' : s + 's'; }
  function fmtClock(n) { return Math.floor(n / 60) + ':' + pad(n % 60); }
  function enter(el, frames, ms) {
    if (!el || !el.animate || doc.visibilityState !== 'visible') return;
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    try { el.animate(frames, { duration: ms, easing: EASE }); } catch (e) { /* the final frame is the default */ }
  }

  var MK = {
    needs: '<span class="mk mk-needs" role="img" aria-label="Needs you" title="Needs you"></span>',
    working: '<span class="mk mk-work" role="img" aria-label="Working" title="Working"></span>',
    unread: '<span class="mk mk-unread" role="img" aria-label="Unread reply" title="Unread reply"></span>'
  };

  // ---------------------------------------------------------------- runtime state on top of the sample data
  var S = { open: { orbit: true }, all: {} };
  var R = {}, virt = {};
  var cur = { view: 'home', q: new URLSearchParams('') }, curConv = null, base = null;
  var stack = [window.location.hash], replacing = false;
  var streamT = null, streamD = null, recT = null, recSec = 7, wasVoice = false, wasPhone = null;
  var fsel = 0, fitems = [], lastSp = null;
  var drafts = {}, pendingSwap = null, msel = -1, mitems = [], psel = 0, pitems = [];
  var BAN = '<svg class="ic" xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="m4.9 4.9 14.2 14.2"/></svg>';

  // ---- projects collapse: remembered per project; `#home?folded=1` and the swipe states use a transient map instead
  var FOLD_KEY = 'ortzi.phone.folded', fold = {}, foldTmp = null;
  try { fold = JSON.parse(window.localStorage.getItem(FOLD_KEY) || '{}') || {}; } catch (e) { fold = {}; }
  function gkey(botId, projectId) { return botId + ':' + (projectId || 'none'); }
  function isFolded(key) { return foldTmp ? !!foldTmp[key] : !!fold[key]; }
  function setFolded(key, on) {
    var m = foldTmp || fold;
    if (on) m[key] = true; else delete m[key];
    if (!foldTmp) { try { window.localStorage.setItem(FOLD_KEY, JSON.stringify(fold)); } catch (e) { /* private mode */ } }
  }

  function conv(id) { return O.conv(id) || virt[id] || null; }
  function rt(id) {
    if (!R[id]) {
      var c = conv(id), lv = O.live(id);
      R[id] = {
        rows: O.transcript(id).map(function (x) { return { role: x.role, blocks: x.blocks, at: x.at, live: x.live, seconds: x.seconds }; }),
        live: lv ? { status: lv.status, sec: parseSec(lv.elapsed), steps: lv.steps.slice() } : null,
        queue: lv ? lv.queued.map(function (q) { return { text: q.text }; }) : [],
        held: false, answered: null, sim: !!(lv && lv.simulated), draft: '', model: c.model, effort: c.effort
      };
    }
    return R[id];
  }
  function stateOf(c) { var r = rt(c.id); if (r.live) return 'working'; if (c.state === 'needs' && !r.answered) return 'needs'; return 'idle'; }
  function markOf(c) { var s = stateOf(c); return s === 'needs' ? MK.needs : s === 'working' ? MK.working : c.unread ? MK.unread : ''; }
  function needsList() { return O.needs().filter(function (c) { return stateOf(c) === 'needs'; }); }
  function elsewhere(botId) {
    var r = { working: 0, needs: 0, unread: 0 };
    O.groups(botId).forEach(function (g) { g.sessions.forEach(function (c) { var s = stateOf(c); if (s === 'working') r.working++; if (s === 'needs') r.needs++; if (c.unread) r.unread++; }); });
    return r;
  }

  // ---------------------------------------------------------------- routing (the hash is the history)
  function parse() {
    var h = window.location.hash.replace(/^#/, ''), i = h.indexOf('?');
    var v = (i < 0 ? h : h.slice(0, i)) || 'home';
    return { view: v, q: new URLSearchParams(i < 0 ? '' : h.slice(i + 1)), ok: !!VIEWS[v] };
  }
  function hashFor(id) {
    if (id === 's_mer378') return 'chat';
    if (id === 's_mer377') return 'approval';
    if (id === 'c_juno') return 'question';
    if (id === 'c_orbit' && !phone()) return 'home';
    return 'c?id=' + id;
  }
  function withParam(k) { var q = new URLSearchParams(cur.q.toString()); ['details', 'model', 'voice', 'mq'].forEach(function (x) { q.delete(x); }); q.set(k, '1'); return cur.view + '?' + q.toString(); }
  function withoutParam(k) { var q = new URLSearchParams(cur.q.toString()); q.delete(k); if (k === 'model') q.delete('mq'); var s = q.toString(); return cur.view + (s ? '?' + s : ''); }
  function go(h) { if (window.location.hash !== '#' + h) window.location.hash = h; }
  function swap(h) { if (window.location.hash === '#' + h) return; replacing = true; window.location.replace('#' + h); }
  function back(fallback) { if (stack.length > 1) window.history.back(); else swap(fallback); }
  function closeOver() {
    if (cur.view === 'finder' || cur.view === 'places') return back('home');
    var k = cur.q.get('menu') ? 'menu' : cur.q.get('details') === '1' ? 'details' : cur.q.get('model') === '1' ? 'model' : cur.q.get('voice') === '1' ? 'voice' : null;
    if (k) back(withoutParam(k));
  }
  function overlayOpen() { return cur.view === 'finder' || cur.view === 'places' || !!cur.q.get('menu') || cur.q.get('details') === '1' || cur.q.get('model') === '1'; }

  function route(force) {
    var r = parse();
    if (!r.ok) { replacing = true; window.location.replace('#home'); return; }
    cur = r;
    var ph = phone(), screen, id;
    if (wasPhone !== ph) { force = true; wasPhone = ph; }
    if (r.view === 'finder' || r.view === 'push' || r.view === 'places') {
      screen = base ? base.screen : (ph ? 'home' : 'conv'); id = base ? base.conv : (ph ? null : 'c_orbit');
    } else if (r.view === 'home') {
      screen = ph ? 'home' : 'conv'; id = ph ? null : 'c_orbit';
    } else if (r.view === 'new') {
      var bid = O.bot(r.q.get('bot')) ? r.q.get('bot') : 'orbit', pj = O.project(r.q.get('project')), pid = pj && pj.bot === bid ? pj.id : null;
      var dk = bid + ':' + (pid || ''), od = virt['new'];
      virt['new'] = { id: 'new', bot: bid, kind: 'session', project: pid, title: 'New session', state: 'idle', unread: false, model: 'Opus 5.6', effort: 'High', draftKey: dk };
      if (!od || od.draftKey !== dk) { rt('new').draft = drafts[dk] || ''; force = true; }
      screen = 'conv'; id = 'new';
    } else if (r.view === 'bot') {
      screen = 'conv'; id = (O.bot(r.q.get('id')) || O.bot('orbit')).chat;
    } else {
      screen = 'conv';
      id = r.view === 'chat' ? 's_mer378' : r.view === 'approval' ? 's_mer377' : r.view === 'question' ? 'c_juno' : (O.conv(r.q.get('id')) ? r.q.get('id') : 'c_orbit');
    }
    if (!ph && screen === 'home') { screen = 'conv'; id = 'c_orbit'; }
    if (ph && screen === 'conv' && !id) screen = 'home';
    base = { screen: screen, conv: id };
    body.dataset.screen = screen; body.dataset.view = r.view; body.dataset.m = ph ? 'phone' : 'desk';

    var sp = r.view === 'home' ? r.q.toString() : '', hold = false;
    if (sp !== lastSp && r.view === 'home') {
      if (r.q.get('open') === '0') { S.open = {}; force = true; }
      if (r.q.get('swipe') === '1' || r.q.get('archived') === '1') { S.open.orbit = true; foldTmp = {}; force = true; }
      else if (r.q.get('folded') === '1') { S.open.orbit = true; foldTmp = {}; O.groups('orbit').forEach(function (g) { foldTmp[gkey('orbit', g.project)] = true; }); force = true; }
      if (r.q.get('archived') === '1' && !lastArch) {
        var fi = firstIdle();
        if (fi && O.archive(fi)) { lastArch = fi; clearTimeout(snackT); snack = { label: 'Archived', title: O.conv(fi).title, undo: true, sticky: true }; }
      }
    }
    if (r.view === 'home' && foldTmp && r.q.get('folded') !== '1' && r.q.get('swipe') !== '1' && r.q.get('archived') !== '1' && !r.q.get('menu')) { foldTmp = null; force = true; }
    lastSp = sp; hold = r.view === 'home' && r.q.get('swipe') === '1';
    var changed = force || id !== curConv, curConvPrev = curConv;
    curConv = id;
    if (id) {
      var c = conv(id);
      if (c.kind === 'session' && id !== 'new') { S.open[c.bot] = true; if (id !== curConvPrev && isFolded(gkey(c.bot, c.project))) setFolded(gkey(c.bot, c.project), false); }
      if (r.q.get('demo') === '1') rt(id).sim = true;
    }
    var voice = !!id && r.q.get('voice') === '1';
    if (changed) { renderNav(); if (id) renderMain(); else mainEl.innerHTML = ''; if (hold) holdSwipe(); }
    else if (id && voice !== wasVoice) renderCmp();
    wasVoice = voice;
    if (r.view === 'push') renderPush();
    syncSim(); renderLayer();
    if (id === 'new' && changed && !overlayOpen() && !voice) { var fta = $('#ta'); if (fta) fta.focus({ preventScroll: true }); }
  }

  // ---------------------------------------------------------------- navigation: one tree
  function reduce() { return window.matchMedia('(prefers-reduced-motion: reduce)').matches; }
  function syncData(id) { var c = O.conv(id); if (c) c.state = stateOf(c); }
  function sesRow(c) {
    var m = markOf(c), t = c.title, k = '', i = t.indexOf(' · '), can = O.canArchive(c.id);
    if (i > 0 && /^[A-Z]+-\d+$/.test(t.slice(0, i))) { k = t.slice(0, i); t = t.slice(i + 3); }
    return '<div class="sw" data-row="' + c.id + '"><button class="ses' + (curConv === c.id ? ' sel' : '') + (m ? ' act' : '') + (can ? ' can' : '') + '" data-conv="' + c.id + '" title="' + esc(c.title) + '">' +
      '<span class="t">' + (k ? '<span class="k">' + k + '</span>' : '') + esc(t) + '</span>' +
      '<span class="end">' + (m || '<span class="tm">' + esc(c.at) + '</span>') + '</span></button>' +
      (can ? '<button class="arch" data-arch="' + c.id + '" tabindex="-1" aria-label="Archive" title="Archive · E">' + IC('archive', 15) + '</button>' : '') + '</div>';
  }
  function groupMark(g) {
    var best = '';
    g.sessions.forEach(function (c) { var s = stateOf(c); if (s === 'needs') best = 'needs'; else if (s === 'working' && best !== 'needs') best = 'working'; else if (c.unread && !best) best = 'unread'; });
    return best ? MK[best] : '';
  }
  function groupHtml(b, g) {
    var key = gkey(b.id, g.project), folded = isFolded(key), place = g.project ? O.placeLabel(b.id, g.project) : '';
    var pick = g.sessions.filter(function (c) { return stateOf(c) !== 'idle' || c.unread; });
    for (var i = 0; i < g.sessions.length && pick.length < 3; i++) if (pick.indexOf(g.sessions[i]) < 0) pick.push(g.sessions[i]);
    g.sessions.forEach(function (c) { if (c.id === curConv && pick.indexOf(c) < 0) pick.push(c); });
    var shown = g.sessions.filter(function (c) { return pick.indexOf(c) >= 0; });
    var rest = g.sessions.filter(function (c) { return pick.indexOf(c) < 0; });
    var h = '<div class="grp" data-g="' + key + '"><div class="grp-h">' +
      '<button class="gh" data-fold="' + key + '" aria-expanded="' + !folded + '" title="' + esc(g.name) + '">' + IC('chevron-right', 14) + '<span class="gn">' + esc(g.name) + '</span><span class="gc">' + g.total + '</span><span class="gm">' + groupMark(g) + '</span></button>' +
      (g.project ? '<button class="gplus" data-new="' + b.id + '" data-proj="' + g.project + '" aria-label="New session in ' + esc(place) + '" title="New session in ' + esc(place) + '">' + IC('plus', 18) + '</button>' : '') + '</div>' +
      '<div class="fold pf' + (folded ? '' : ' open') + '"><div>' + shown.map(sesRow).join('');
    if (rest.length) {
      var all = !!S.all[key];
      h += '<button class="more" data-all="' + key + '" data-total="' + g.total + '" aria-expanded="' + all + '"><span>' + (all ? 'Show less' : 'All ' + g.total) + '</span>' + IC('chevron-down', 14) + '</button>';
      h += '<div class="fold rest' + (all ? ' open' : '') + '"><div>' + rest.map(sesRow).join('') + '</div></div>';
    }
    return h + '</div></div></div>';
  }
  function renderNav() {
    var sc = $('.nav-scroll', navEl), keep = sc ? sc.scrollTop : 0, av = phone() ? 48 : 44;
    held = null;
    var fa = doc.activeElement && navEl.contains(doc.activeElement) ? doc.activeElement : null;
    var fkey = fa && fa.getAttribute('data-conv') ? '.' + fa.className.split(' ')[0] + '[data-conv="' + fa.getAttribute('data-conv') + '"]' : null;
    var h = '<div class="nav-top"><div class="brand">Ortzi</div>' +
      '<button class="find" data-act="finder" aria-label="Search" title="Search">' + IC('search', 16) + '<span>Search</span><kbd>⌘K</kbd></button>' +
      '<button class="ibtn" data-act="new" aria-label="New session in a bot or a project" title="New session">' + IC('plus', 18) + '</button></div><div class="nav-scroll">';
    var nd = needsList();
    if (nd.length) {
      h += '<section aria-label="Needs you"><div class="sec-h">Needs you</div>';
      nd.forEach(function (c) {
        var rq = O.request(c.id);
        h += '<button class="need" data-conv="' + c.id + '"><span class="nf">' + FACE(c.bot, 22) + '</span><span class="t">' + esc(rq.title) + '</span>' +
          '<span class="w"><span class="pth">' + pathHtml(O.path(c)) + '</span><i class="sep"></i><span>' + esc(rq.waiting) + '</span></span>' +
          '<span class="end">' + MK.needs + '</span></button>';
      });
      h += '</section>';
    }
    h += '<section aria-label="Bots"><div class="sec-h">Bots</div>';
    O.bots.forEach(function (b, i) {
      var c = O.conv(b.chat), groups = O.groups(b.id), open = !!S.open[b.id], el = elsewhere(b.id);
      var s = stateOf(c), m = markOf(c), rq = s === 'needs' ? O.request(c.id) : null;
      h += '<div class="bot" data-bot="' + b.id + '"' + (open ? ' data-open="1"' : '') + '><div class="bot-row' + (curConv === c.id ? ' sel' : '') + (rq ? ' needs' : (s === 'idle' && c.unread ? ' unread' : '')) + '"><div class="bot-in">';
      h += '<button class="tw" data-tw="' + b.id + '" aria-expanded="' + open + '" aria-label="Sessions of ' + esc(b.name) + '" title="Sessions of ' + esc(b.name) + '"><i>' + IC('chevron-right', 14) + '</i></button>';
      h += '<button class="hit" data-conv="' + c.id + '" title="' + esc(b.name) + ' bot chat · ⌘' + (i + 1) + '">' + FACE(b.id, av) +
        '<span class="txt"><span class="l1"><span class="nm">' + esc(b.name) + '</span><span class="tm">' + esc(c.at) + '</span></span>' +
        '<span class="l2"><span class="pv">' + esc(rq ? rq.title : (c.preview || '')) + '</span>' + (m ? '<span class="end">' + m + '</span>' : '') + '</span></span></button></div></div>';
      var parts = [];
      if (el.needs) parts.push('<span class="e-n">' + MK.needs + el.needs + ' needs you</span>');
      if (el.working) parts.push('<span>' + el.working + ' working</span>');
      if (el.unread) parts.push('<span>' + el.unread + ' unread</span>');
      if (parts.length) h += '<div class="fold else' + (open ? '' : ' open') + '"><div><button class="else-b" data-tw="' + b.id + '" title="Show the sessions of ' + esc(b.name) + '"><span class="e-l">Sessions</span>' + parts.join('<i class="sep"></i>') + '</button></div></div>';
      h += '<div class="fold kids' + (open ? ' open' : '') + '"><div><button class="ns" data-new="' + b.id + '" aria-label="New session in ' + esc(b.name) + '" title="New session in ' + esc(b.name) + '">' + IC('plus', 16) + '<span>New session</span></button>' +
        groups.map(function (g) { return groupHtml(b, g); }).join('') + '</div></div>';
      h += '</div>';
    });
    navEl.innerHTML = h + '</section></div>' + snackHtml();
    syncInert();
    $('.nav-scroll', navEl).scrollTop = keep;
    if (fkey) { var fn = $(fkey, navEl); if (fn && !fn.closest('[inert]')) fn.focus({ preventScroll: true }); }
  }
  // A closed fold is out of hit-testing and out of the accessibility tree: inert at once, display none after the transition.
  function syncInert() { $$('.fold', navEl).forEach(function (f) { var open = f.classList.contains('open'), inner = f.firstElementChild; clearTimeout(f._t); inner.inert = !open; inner.hidden = !open; }); }
  function setFold(f, open) {
    if (!f) return;
    var inner = f.firstElementChild; clearTimeout(f._t);
    if (open) { inner.hidden = false; inner.inert = false; void f.offsetHeight; f.classList.add('open'); }
    else { f.classList.remove('open'); inner.inert = true; f._t = setTimeout(function () { if (!f.classList.contains('open')) inner.hidden = true; }, reduce() ? 0 : 300); }
  }
  function toggleBot(id, want) {
    var el = $('.bot[data-bot="' + id + '"]', navEl); if (!el || !$('.kids', el)) return;
    var open = want == null ? !S.open[id] : want;
    S.open[id] = open;
    if (open) el.setAttribute('data-open', '1'); else el.removeAttribute('data-open');
    setFold($('.kids', el), open);
    setFold($('.else', el), !open);
    $('.tw', el).setAttribute('aria-expanded', String(open));
  }
  function toggleAll(btn) {
    var key = btn.getAttribute('data-all'), all = !S.all[key];
    S.all[key] = all;
    btn.setAttribute('aria-expanded', String(all));
    btn.firstElementChild.textContent = all ? 'Show less' : 'All ' + btn.getAttribute('data-total');
    setFold(btn.nextElementSibling, all);
  }
  function toggleFold(btn) {
    var key = btn.getAttribute('data-fold'), folded = !isFolded(key);
    setFolded(key, folded);
    btn.setAttribute('aria-expanded', String(!folded));
    setFold(btn.parentNode.nextElementSibling, !folded);
  }
  function draftHash(botId, projectId) { return 'new?bot=' + botId + (projectId ? '&project=' + projectId : ''); }

  // ---- archive and read state: a toast with Undo (desktop) or a snackbar (phone)
  var snack = null, snackT = null, lastArch = null;
  function snackHtml() {
    if (!snack) return '';
    return '<div class="snack" role="status"><span class="s-t"><b>' + esc(snack.label) + '</b>' + (snack.title ? '<span>' + esc(snack.title) + '</span>' : '') + '</span>' +
      (snack.undo ? '<button data-undo="1">Undo<kbd>⌘Z</kbd></button>' : '') + '</div>';
  }
  function hideSnack() { clearTimeout(snackT); snack = null; var el = $('.snack', navEl); if (el) el.parentNode.removeChild(el); }
  function showSnack(o) {
    hideSnack(); snack = o;
    navEl.insertAdjacentHTML('beforeend', snackHtml());
    enter($('.snack', navEl), [{ opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'none' }], 200);
    if (!o.sticky) snackT = setTimeout(hideSnack, 5000);
  }
  function firstIdle() {
    var g = O.groups('orbit')[0], out = null;
    if (g) g.sessions.some(function (c) { if (O.canArchive(c.id)) { out = c.id; return true; } return false; });
    return out;
  }
  function doArchive(id, sticky) {
    var c = O.conv(id); if (!c || !O.archive(id)) return false;
    lastArch = id;
    renderNav(); showSnack({ label: 'Archived', title: c.title, undo: true, sticky: !!sticky });
    if (curConv === id) go(hashFor(O.bot(c.bot).chat));
    return true;
  }
  function undoArchive() {
    if (!lastArch) return;
    var id = lastArch; lastArch = null;
    O.restore(id); hideSnack(); renderNav();
    var w = $('.sw[data-row="' + id + '"]', navEl);
    if (w) enter(w, [{ height: '0px', opacity: 0 }, { height: w.offsetHeight + 'px', opacity: 1 }], 220);
  }
  function collapseRow(wrap, done) {
    wrap.style.height = wrap.offsetHeight + 'px'; wrap.style.transition = 'height 200ms ' + EASE + ', opacity 200ms ' + EASE;
    void wrap.offsetHeight;
    wrap.style.height = '0px'; wrap.style.opacity = '0';
    setTimeout(done, 210);
  }
  function archiveRow(id, viaKey) {
    if (!O.canArchive(id)) { var why = O.whyNotArchive(id); if (why) showSnack({ label: why, title: '', undo: false }); return; }
    var w = $('.sw[data-row="' + id + '"]', navEl), next = null;
    if (w && viaKey && doc.activeElement && w.contains(doc.activeElement)) {
      var rows = $$('.ses', navEl).filter(function (x) { return !x.closest('[inert]'); }), i = rows.indexOf($('.ses', w)), n = rows[i + 1] || rows[i - 1];
      next = n ? n.getAttribute('data-conv') : null;
    }
    function fin() { doArchive(id); if (next) { var f = $('.ses[data-conv="' + next + '"]', navEl); if (f) f.focus(); } }
    if (w && doc.visibilityState === 'visible' && !reduce()) collapseRow(w, fin); else fin();
  }

  // ---- swipe on the phone (pointer events, so a mouse drag works too)
  var sw = null, swLock = 0, lpDone = false, held = null;
  function swTarget(el) {
    var s = el.closest('.ses'); if (s) return { wrap: s.parentNode, row: s, id: s.getAttribute('data-conv'), kind: 'ses' };
    var b = el.closest('.bot-in'); if (b) return { wrap: b.parentNode, row: b, id: $('.hit', b).getAttribute('data-conv'), kind: 'bot' };
    return null;
  }
  function swBegin(t) {
    var bg = doc.createElement('div'); bg.className = 'sw-bg';
    t.wrap.insertBefore(bg, t.wrap.firstChild); t.wrap.classList.add('swiping');
    t.bg = bg; t.w = t.wrap.offsetWidth; t.side = ''; t.dx = 0; t.armed = false;
    t.row.style.transition = 'none';
  }
  function swUpdate(t, dx) {
    var c = O.conv(t.id), side = dx < 0 ? 'left' : 'right', tx = dx, armed = false, cls = 'sw-bg', html = '', fade = '';
    if (side === 'left') {
      if (t.kind === 'bot') { tx = -24 * (1 - Math.exp(dx / 70)); cls += ' r'; }
      else if (!O.canArchive(t.id)) { tx = -56 * (1 - Math.exp(dx / 90)); cls += ' no'; html = BAN; }
      else { tx = Math.max(dx, -t.w); armed = -dx >= t.w * 0.4; cls += ' r'; html = '<span>' + IC('archive', 18) + 'Archive</span>'; }
    } else {
      tx = Math.min(dx, t.w); armed = dx >= t.w * 0.4; cls += ' l';
      html = '<span>' + IC(c.unread ? 'eye' : 'circle-dot', 18) + (c.unread ? 'Mark read' : 'Mark unread') + '</span>';
    }
    if (t.side !== side) { t.bg.innerHTML = html; t.side = side; }
    t.bg.className = cls + (armed ? ' armed' : ''); t.bg.style.opacity = fade;
    t.row.style.transform = 'translate3d(' + tx.toFixed(1) + 'px,0,0)';
    t.armed = armed; t.dx = dx;
  }
  function swClean(t) {
    if (t.bg && t.bg.parentNode) t.bg.parentNode.removeChild(t.bg);
    t.wrap.classList.remove('swiping'); t.row.style.transition = ''; t.row.style.transform = '';
  }
  function swReturn(t, done) {
    t.row.style.transition = 'transform 200ms ' + EASE; t.row.style.transform = 'translate3d(0,0,0)';
    if (t.bg) { t.bg.style.transition = 'opacity 200ms ' + EASE; if (t.bg.classList.contains('no')) t.bg.style.opacity = '0'; }
    setTimeout(function () { swClean(t); if (done) done(); }, 210);
  }
  function swCommit(t) {
    if (t.side === 'right') { O.setUnread(t.id, !O.conv(t.id).unread); swReturn(t, renderNav); return; }
    if (reduce()) { try { t.wrap.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 150, fill: 'forwards' }); } catch (e) { /* plain */ } setTimeout(function () { doArchive(t.id); }, 160); return; }
    t.row.style.transition = 'transform 180ms ' + EASE; t.row.style.transform = 'translate3d(' + (-t.w) + 'px,0,0)';
    setTimeout(function () { collapseRow(t.wrap, function () { doArchive(t.id); }); }, 180);
  }
  function holdSwipe() {
    var id = firstIdle(), row = id ? $('.ses[data-conv="' + id + '"]', navEl) : null; if (!row) return;
    if (!phone()) { row.parentNode.classList.add('hov'); return; }
    var t = swTarget(row); swBegin(t); swUpdate(t, -Math.round(t.w * 0.46)); held = t;
  }
  var lpGuard = false;
  function openMenu(id) { lpGuard = true; go('home?menu=' + id); }
  doc.addEventListener('pointerdown', function () { lpGuard = false; }, true);
  function swFinish(e, cancel) {
    var t = sw; if (!t || e.pointerId !== t.pid) return;
    clearTimeout(t.lp); sw = null;
    if (!t.active) return;
    swLock = Date.now();
    var v = Math.abs(t.dx) / Math.max(1, performance.now() - t.t0), flick = Math.abs(t.dx) > 36 && v > 0.55;
    var can = t.side === 'right' || (t.side === 'left' && t.kind === 'ses' && O.canArchive(t.id));
    if (!cancel && can && (t.armed || flick)) swCommit(t);
    else if (!cancel && t.side === 'left' && t.kind === 'ses' && t.dx < -24 && O.whyNotArchive(t.id)) { var why = O.whyNotArchive(t.id); swReturn(t, function () { showSnack({ label: why, title: '', undo: false }); }); }
    else swReturn(t);
  }
  navEl.addEventListener('pointerdown', function (e) {
    lpDone = false;
    if (held) { var ht = held; held = null; swReturn(ht); }
    if (!phone() || sw || (e.pointerType === 'mouse' && e.button !== 0)) return;
    if (e.clientX < 24 || e.clientX > window.innerWidth - 24) return;
    if (e.target.closest('.tw, .snack, .more, .else-b')) return;
    var t = swTarget(e.target); if (!t || t.row.closest('[inert]')) return;
    t.x0 = e.clientX; t.y0 = e.clientY; t.pid = e.pointerId; t.active = false;
    t.lp = setTimeout(function () { if (sw === t && !t.active) { sw = null; lpDone = true; openMenu(t.id); } }, 520);
    sw = t;
  });
  navEl.addEventListener('pointermove', function (e) {
    var t = sw; if (!t || e.pointerId !== t.pid) return;
    var dx = e.clientX - t.x0, dy = e.clientY - t.y0, ax = Math.abs(dx), ay = Math.abs(dy);
    if (!t.active) {
      if (ax > 8 || ay > 8) clearTimeout(t.lp);
      if (ay > 10 && ay >= ax) { sw = null; return; }
      if (ax < 10 || ax < ay * 1.5) return;
      t.active = true; t.t0 = performance.now();
      try { t.row.setPointerCapture(t.pid); } catch (err) { /* a synthetic pointer */ }
      swBegin(t);
    }
    swUpdate(t, dx);
  });
  navEl.addEventListener('pointerup', function (e) { swFinish(e, false); });
  navEl.addEventListener('pointercancel', function (e) { swFinish(e, true); });
  navEl.addEventListener('contextmenu', function (e) {
    if (!phone()) return;
    var t = swTarget(e.target); if (!t) return;
    e.preventDefault();
    if (lpDone || (sw && sw.active)) return;
    if (sw) clearTimeout(sw.lp);
    sw = null; lpDone = true; openMenu(t.id);
  });

  navEl.addEventListener('click', function (e) {
    if (lpDone || Date.now() - swLock < 400) { lpDone = false; e.preventDefault(); return; }
    var t = e.target.closest('button'); if (!t) return;
    if (t.hasAttribute('data-undo')) return undoArchive();
    if (t.hasAttribute('data-arch')) return archiveRow(t.getAttribute('data-arch'), false);
    if (t.hasAttribute('data-tw')) return toggleBot(t.getAttribute('data-tw'), t.classList.contains('else-b') ? true : null);
    if (t.hasAttribute('data-all')) return toggleAll(t);
    if (t.hasAttribute('data-fold')) return toggleFold(t);
    if (t.hasAttribute('data-new')) return go(draftHash(t.getAttribute('data-new'), t.getAttribute('data-proj')));
    if (t.hasAttribute('data-conv')) return go(hashFor(t.getAttribute('data-conv')));
    var act = t.getAttribute('data-act');
    if (act === 'finder') go('finder');
    if (act === 'new') go('places');
  });
  navEl.addEventListener('keydown', function (e) {
    var k = e.key; if (k !== 'ArrowDown' && k !== 'ArrowUp' && k !== 'ArrowRight' && k !== 'ArrowLeft') return;
    var a = doc.activeElement; if (!a || !navEl.contains(a)) return;
    if (k === 'ArrowRight' || k === 'ArrowLeft') {
      var bot = a.closest('.bot'); if (!bot || !a.closest('.bot-row')) return;
      e.preventDefault(); toggleBot(bot.getAttribute('data-bot'), k === 'ArrowRight'); return;
    }
    var items = $$('.need, .hit, .ses, .more, .else-b', navEl).filter(function (x) { return !x.closest('[inert]'); });
    var i = items.indexOf(a.classList.contains('tw') ? a.nextElementSibling : a); if (i < 0) return;
    e.preventDefault();
    var n = items[i + (k === 'ArrowDown' ? 1 : -1)]; if (n) n.focus();
  });

  // ---------------------------------------------------------------- conversation
  function blocksHtml(bl) {
    return (bl || []).map(function (b) {
      if (b.p != null) return '<p>' + inl(b.p) + '</p>';
      if (b.ul) return '<ul>' + b.ul.map(function (x) { return '<li>' + inl(x) + '</li>'; }).join('') + '</ul>';
      if (b.code) return '<pre><code>' + esc(b.code) + '</code></pre>';
      return '';
    }).join('');
  }
  function rowHtml(row, i) {
    var at = row.at ? '<span class="at">' + esc(row.at) + '</span>' : '';
    if (row.role === 'receipt') return '<div class="receipt" data-i="' + i + '">' + IC('check', 14) + '<span>' + esc(row.text) + '</span></div>';
    if (row.role === 'assistant') return '<div class="msg bot" data-i="' + i + '"><div class="body">' + blocksHtml(row.blocks) + '</div>' + (row.sim ? '<span class="sim">Simulated</span>' : '') + at + '</div>';
    if (row.role === 'voice') {
      var bars = ''; for (var j = 0; j < 22; j++) bars += '<i style="height:' + (4 + Math.round(13 * Math.abs(Math.sin(j * 1.7 + 1)))) + 'px"></i>';
      return '<div class="msg me" data-i="' + i + '"><div class="bub voice" aria-label="Voice note">' + IC('play', 14) + '<span class="vw">' + bars + '</span><span>' + fmtClock(row.seconds || 0) + '</span></div>' + at + '</div>';
    }
    var steer = row.role === 'steer';
    return '<div class="msg me' + (steer ? ' steer' : '') + '" data-i="' + i + '">' +
      (steer ? '<span class="steer-tag" title="Sent while the turn ran">' + IC('corner-down-right', 13) + 'Steer</span>' : '') +
      '<div class="bub">' + blocksHtml(row.blocks) + '</div>' + at + '</div>';
  }
  function renderMain() {
    var c = conv(curConv), b = O.bot(c.bot), bot = c.kind === 'botchat', draft = c.id === 'new';
    var place = O.placeLabel(c.bot, c.project);
    mainEl.innerHTML =
      '<header class="hd' + (draft ? ' draft' : '') + '"><button class="ibtn up" data-act="up" aria-label="Back" title="Back">' + IC('arrow-left', 22) + '</button>' +
      '<span class="hf">' + FACE(b.id, 24) + '</span>' +
      (draft
        ? '<button class="hd-t place" data-act="place" aria-haspopup="dialog" aria-label="New session in ' + esc(place) + '. Change the place" title="Change the place"><span class="ttl">New session</span><span class="pchip">' + pathHtml(place) + IC('chevron-down', 13) + '</span></button>'
        : '<div class="hd-t"><h1 class="ttl">' + esc(bot ? b.name : c.title) + '</h1><div class="path">' + (bot ? '<span>Bot chat</span>' : pathHtml(O.path(c))) + '</div></div>') +
      '<span class="grow"></span><span class="sim" id="simtag" hidden>Simulated</span>' +
      (draft ? '' : '<button class="ibtn hd-plus" data-act="newhere" aria-label="New session in ' + esc(place) + '" title="New session in ' + esc(place) + '">' + IC('plus', 22) + '</button>') + '</header>' +
      '<div class="tx" id="tx"><div class="col" id="txcol"></div></div>' +
      '<div class="dock"><div class="col"><div id="req"></div><div id="queue"></div><div id="cmp"></div></div></div>';
    renderTx(); renderReq(); renderQueue(); renderCmp(); scrollEnd();
  }
  function renderTx(from) {
    var c = conv(curConv), r = rt(c.id), col = $('#txcol'); if (!col) return;
    var h = '';
    if (!r.rows.length && !r.live) h = '<div class="empty">' + (c.id === 'new' ? 'The session starts with your first message.' : 'No sample messages in this conversation') + '</div>';
    r.rows.forEach(function (row, i) { h += rowHtml(row, i); });
    if (r.live) h += '<div class="live-w"><button class="live" id="live" data-act="details" aria-haspopup="dialog" title="Show the recent steps">' + MK.working + '<span class="st">' + esc(r.live.status) + '</span><span class="el">' + fmtSec(r.live.sec) + '</span></button></div>';
    col.innerHTML = h;
    if (from != null) $$('[data-i]', col).forEach(function (el) { if (+el.getAttribute('data-i') >= from) enter(el, [{ opacity: 0, transform: 'translateY(6px)' }, { opacity: 1, transform: 'none' }], 240); });
  }
  function scrollEnd() { var tx = $('#tx'); if (tx) tx.scrollTop = tx.scrollHeight; }
  function syncSim() { var t = $('#simtag'); if (t && curConv) t.hidden = !rt(curConv).sim; }

  function renderReq() {
    var el = $('#req'); if (!el) return;
    var c = conv(curConv), rq = O.request(c.id), r = rt(c.id);
    if (!rq || r.answered) { el.innerHTML = ''; return; }
    var head = '<div class="req-h">' + MK.needs + '<h2>' + esc(rq.title) + '</h2><span class="req-w" title="Waiting for you">' + esc(rq.waiting) + '</span></div>';
    if (rq.type === 'approval') {
      var cls = ['quiet', 'sec', 'pri'];
      el.innerHTML = '<section class="req" aria-label="Approval request">' + head + '<pre class="req-cmd"><code>' + esc(rq.command) + '</code></pre><p class="req-r">' + esc(rq.reason) + '</p><div class="req-a">' +
        rq.actions.map(function (a, i) { return '<button class="btn ' + cls[i] + '" data-ans="' + RECEIPTS[i] + '">' + esc(a) + (i === 2 ? '<kbd>⌘↵</kbd>' : '') + '</button>'; }).join('') + '</div></section>';
    } else {
      el.innerHTML = '<section class="req" aria-label="Question">' + head + '<div class="req-c">' +
        rq.choices.map(function (x) { return '<button class="btn sec" data-ans="Answered: ' + esc(x) + '">' + esc(x) + '</button>'; }).join('') + '</div>' +
        (rq.allowText ? '<form class="req-f"><input type="text" placeholder="Another answer" aria-label="Another answer" autocomplete="off"><button class="send sm" type="submit" aria-label="Send the answer" title="Send the answer"><i>' + IC('arrow-up', 15, 2.25) + '</i></button></form>' : '') + '</section>';
    }
  }
  function answer(text) {
    var r = rt(curConv); if (r.answered) return;
    var n = r.rows.length, card = $('#req .req');
    r.answered = text; r.rows.push({ role: 'receipt', text: text + ' · ' + NOW }); syncData(curConv);
    renderTx(n); renderNav();
    if (card && card.animate && doc.visibilityState === 'visible') {
      var hgt = card.offsetHeight;
      card.style.overflow = 'hidden';
      var an = card.animate([{ height: hgt + 'px', opacity: 1, marginBottom: '10px' }, { height: '0px', opacity: 0, marginBottom: '0px', paddingTop: '0px', paddingBottom: '0px' }], { duration: 260, easing: EASE });
      an.onfinish = function () { renderReq(); scrollEnd(); };
    } else renderReq();
    scrollEnd();
  }

  function renderQueue() {
    var el = $('#queue'); if (!el) return;
    var r = rt(curConv);
    if (!r.queue.length) { el.innerHTML = ''; return; }
    var h = '<div class="tray" role="group" aria-label="Queued messages">';
    r.queue.forEach(function (q, i) {
      h += '<div class="q">' + (i === 0 ? '<span class="q-l">' + (r.held ? 'Queue held' : 'Queued') + '</span>' : '') + '<span class="q-t" title="' + esc(q.text) + '">' + esc(q.text) + '</span>' +
        (i === 0 && r.held ? '<button class="btn sm sec" data-act="resume">Resume</button>' : '') +
        '<button class="ibtn sm" data-qe="' + i + '" aria-label="Edit the queued message" title="Edit">' + IC('pencil', 15) + '</button>' +
        '<button class="ibtn sm" data-qx="' + i + '" aria-label="Remove the queued message" title="Remove">' + IC('x', 15) + '</button></div>';
    });
    el.innerHTML = h + '</div>';
  }

  function renderCmp() {
    var el = $('#cmp'); if (!el) return;
    var c = conv(curConv), r = rt(c.id);
    stopRec();
    if (cur.q.get('voice') === '1') {
      var bars = ''; for (var i = 0; i < 72; i++) bars += '<i style="height:' + amp(i) + 'px"></i>';
      el.innerHTML = '<div class="cmp rec" role="group" aria-label="Recording a voice note"><div class="rec-top">' +
        '<button class="ibtn" data-act="voice-x" aria-label="Discard the voice note" title="Discard">' + IC('trash-2', 18) + '</button>' +
        '<span class="rec-l"><i class="rec-dot"></i>Recording</span><span class="rec-t" id="rect">' + fmtClock(recSec) + '</span><span class="grow"></span>' +
        '<button class="send" data-act="voice-send" data-mode="send" aria-label="Send the voice note" title="Send the voice note"><i>' + IC('arrow-up', 16, 2.25) + '</i></button></div>' +
        '<div class="wave" id="wave" aria-hidden="true">' + bars + '</div></div>';
      startRec();
      return;
    }
    el.innerHTML = '<div class="cmp"><textarea id="ta" rows="1" aria-label="Message">' + esc(r.draft) + '</textarea><div class="cmp-bar">' +
      '<button class="ibtn" aria-label="Attach a file" title="Attach a file">' + IC('paperclip', 18) + '</button>' +
      '<button class="chip" id="mchip" data-act="model" aria-haspopup="dialog" title="Model and effort"><span id="mlabel"></span>' + IC('chevron-down', 14) + '</button><span class="grow"></span>' +
      '<button class="btn sm quiet" id="qbtn" data-act="queue" title="Send after this turn" hidden>Queue<kbd>⌥↵</kbd></button>' +
      '<button class="ibtn hide-typing" data-act="voice" aria-label="Record a voice note" title="Record a voice note">' + IC('mic', 18) + '</button>' +
      '<button class="send" id="send" data-act="send"><i></i></button></div></div>';
    syncSend();
  }
  function syncSend() {
    var ta = $('#ta'); if (!ta) return;
    var c = conv(curConv), r = rt(c.id), working = !!r.live, has = ta.value.trim().length > 0;
    var mode = working ? (has ? 'steer' : 'stop') : 'send', s = $('#send');
    ta.placeholder = (working ? 'Steer ' : 'Message ') + O.bot(c.bot).name;
    $('#mlabel').textContent = r.model + ' · ' + r.effort;
    $('#qbtn').hidden = !(working && has);
    ta.parentNode.setAttribute('data-has', has ? '1' : '0');
    if (s.getAttribute('data-mode') !== mode || !s.firstChild.firstChild) {
      s.setAttribute('data-mode', mode);
      s.firstChild.innerHTML = mode === 'steer' ? 'Steer<kbd>↵</kbd>' : IC(mode === 'stop' ? 'square' : 'arrow-up', mode === 'stop' ? 11 : 16, 2.25);
      var label = mode === 'stop' ? 'Stop the turn' : mode === 'steer' ? 'Send as a steer' : 'Send';
      s.title = label; s.setAttribute('aria-label', label);
    }
    s.disabled = mode === 'send' && !has;
    ta.style.height = 'auto'; ta.style.height = Math.min(Math.max(ta.scrollHeight, phone() ? 48 : 0), 168) + 'px';
  }

  function stopStream() { if (streamT) { clearInterval(streamT); streamT = null; } if (streamD) { clearTimeout(streamD); streamD = null; } }
  function stream(row, idx, id, text) {
    var words = text.split(' '), i = 0;
    streamD = setTimeout(function () {
      streamD = null;
      streamT = setInterval(function () {
        i++; row.blocks = [{ p: words.slice(0, i).join(' ') }];
        if (curConv === id) { var p = $('#txcol [data-i="' + idx + '"] .body p'); if (p) p.textContent = row.blocks[0].p; scrollEnd(); }
        if (i >= words.length) { clearInterval(streamT); streamT = null; }
      }, 70);
    }, 520);
  }
  function steer(text, role) {
    var r = rt(curConv), n = r.rows.length;
    stopStream();
    r.rows.forEach(function (x) { x.live = false; });
    r.rows.push(role === 'voice' ? { role: 'voice', seconds: recSec, blocks: [], at: NOW } : { role: 'steer', blocks: [{ p: text }], at: NOW });
    var reply = { role: 'assistant', blocks: [{ p: '' }], at: NOW, live: true, sim: true };
    r.rows.push(reply); r.sim = true;
    renderTx(n); syncSim(); scrollEnd();
    stream(reply, n + 1, curConv, SIM_REPLY);
  }
  function startTurn(r) { r.live = { status: 'Starting', sec: 0, steps: [{ at: NOW, text: 'Starting' }] }; r.sim = true; syncData(curConv); }
  function sendMsg(row) {
    var r = rt(curConv), n = r.rows.length;
    r.rows.push(row); startTurn(r);
    renderTx(n); syncSim(); syncSend(); renderNav(); scrollEnd();
  }
  function leaveTo(h) {   // replace the draft in the history, also when a sheet or the recorder sits on top of it
    if ((cur.q.get('voice') === '1' || cur.q.get('model') === '1') && stack.length > 1) { pendingSwap = h; window.history.back(); } else swap(h);
  }
  function createFromDraft(text, voiceSec) {
    var d = virt['new'], r = rt('new');
    var id = O.createSession(d.bot, d.project, text, r.model, r.effort);
    drafts[d.draftKey] = ''; r.draft = '';
    if (voiceSec != null) rt(id).rows = [{ role: 'voice', seconds: voiceSec, blocks: [], at: NOW }];
    S.open[d.bot] = true; setFolded(gkey(d.bot, d.project), false);
    leaveTo(hashFor(id));
  }
  function submit() {
    var ta = $('#ta'); if (!ta) return;
    var text = ta.value.trim(), r = rt(curConv);
    if (curConv === 'new') { if (text) { ta.value = ''; createFromDraft(text); } return; }
    if (!text) { if (r.live) stopTurn(); return; }
    ta.value = ''; r.draft = '';
    if (r.live) steer(text); else sendMsg({ role: 'user', blocks: [{ p: text }], at: NOW });
    syncSend();
  }
  function queueMsg() {
    var ta = $('#ta'), r = rt(curConv), text = ta ? ta.value.trim() : '';
    if (!text || !r.live) return;
    r.queue.push({ text: text }); ta.value = ''; r.draft = ''; r.sim = true;
    renderQueue(); syncSim(); syncSend();
  }
  function stopTurn() {
    var r = rt(curConv); if (!r.live) return;
    stopStream();
    r.rows.forEach(function (x) { x.live = false; });
    r.live = null; r.held = r.queue.length > 0; r.sim = true; syncData(curConv);
    renderTx(); renderQueue(); syncSim(); syncSend(); renderNav();
    if (cur.q.get('details') === '1') closeOver();
  }
  function resume() {
    var r = rt(curConv), q = r.queue.shift(); if (!q) return;
    r.held = false;
    var n = r.rows.length; r.rows.push({ role: 'user', blocks: [{ p: q.text }], at: NOW }); startTurn(r);
    renderTx(n); renderQueue(); syncSim(); syncSend(); renderNav(); scrollEnd();
  }

  // voice note: a recording state inside the composer
  function amp(i) { var v = Math.abs(Math.sin(i * 0.9) * Math.sin(i * 0.23 + 1.3)) * 0.85 + Math.abs(Math.sin(i * 2.7)) * 0.15; return 2 + Math.round(v * 20); }
  function startRec() {
    var tickN = 72, frames = 0;
    recT = setInterval(function () {
      var w = $('#wave'); if (!w) return;
      var first = w.firstElementChild; first.style.height = amp(tickN++) + 'px'; w.appendChild(first);
      if (++frames % 8 === 0) { recSec++; var t = $('#rect'); if (t) t.textContent = fmtClock(recSec); }
    }, 125);
  }
  function stopRec() { if (recT) { clearInterval(recT); recT = null; } }

  mainEl.addEventListener('input', function (e) { if (e.target.id === 'ta') { rt(curConv).draft = e.target.value; if (curConv === 'new') drafts[virt['new'].draftKey] = e.target.value; syncSend(); } });
  mainEl.addEventListener('keydown', function (e) {
    if (e.target.id !== 'ta' || e.key !== 'Enter' || e.isComposing) return;
    if (e.altKey) { e.preventDefault(); queueMsg(); return; }
    if (e.shiftKey || e.metaKey || e.ctrlKey) return;
    e.preventDefault(); submit();
  });
  mainEl.addEventListener('submit', function (e) {
    e.preventDefault();
    var inp = $('input', e.target), v = inp ? inp.value.trim() : '';
    if (v) answer('Answered: ' + v);
  });
  mainEl.addEventListener('click', function (e) {
    var t = e.target.closest('button');
    if (!t) { var m = e.target.closest('.msg'); if (m) m.classList.toggle('show-at'); return; }
    if (t.hasAttribute('data-ans')) return answer(t.getAttribute('data-ans'));
    var r = rt(curConv), ta = $('#ta');
    if (t.hasAttribute('data-qx')) { r.queue.splice(+t.getAttribute('data-qx'), 1); if (!r.queue.length) r.held = false; renderQueue(); return; }
    if (t.hasAttribute('data-qe')) {
      var q = r.queue.splice(+t.getAttribute('data-qe'), 1)[0]; if (!r.queue.length) r.held = false;
      renderQueue(); if (ta && q) { ta.value = q.text; r.draft = q.text; syncSend(); ta.focus(); }
      return;
    }
    switch (t.getAttribute('data-act')) {
      case 'up': back('home'); break;
      case 'details': go(withParam('details')); break;
      case 'model': go(withParam('model')); break;
      case 'voice': recSec = 0; go(withParam('voice')); break;
      case 'voice-x': back(withoutParam('voice')); break;
      case 'place': go('places'); break;
      case 'newhere': go(draftHash(conv(curConv).bot, conv(curConv).project)); break;
      case 'voice-send':
        if (curConv === 'new') { createFromDraft('', recSec); break; }
        if (r.live) steer('', 'voice'); else sendMsg({ role: 'voice', seconds: recSec, blocks: [], at: NOW });
        back(withoutParam('voice')); break;
      case 'send': submit(); if (ta) ta.focus(); break;
      case 'queue': queueMsg(); if (ta) ta.focus(); break;
      case 'resume': resume(); break;
    }
  });

  // ---------------------------------------------------------------- popover (desktop) or bottom sheet (phone)
  function stepsHtml(r) {
    return '<div class="pop-h">Recent steps</div><ol class="steps">' + r.live.steps.map(function (s, i, a) {
      var last = i === a.length - 1;
      return '<li' + (last ? ' class="now"' : '') + '><span class="s-at">' + esc(s.at) + '</span><span class="s-t">' + esc(s.text) + '</span>' + (last ? MK.working : '') + '</li>';
    }).join('') + '</ol>';
  }
  function kbInset() {
    var p = parseInt(cur.q.get('kb') || '0', 10) || 0, vv = window.visualViewport;
    var real = vv ? Math.max(0, window.innerHeight - vv.height - vv.offsetTop) : 0;
    return Math.max(p, real > 80 ? Math.round(real) : 0);
  }
  function syncKb() {
    var el = $('.sheet.tall', layer); if (!el) return;
    var k = kbInset(), ph = $('.kbph', layer);
    el.style.setProperty('--kb', k + 'px'); el.classList.toggle('kb', k > 0);
    if (ph) ph.style.height = k + 'px';
  }
  if (window.visualViewport) window.visualViewport.addEventListener('resize', syncKb);
  function buildTall(kind, label, placeholder, q0, foot) {
    var ph = phone(), sim = parseInt(cur.q.get('kb') || '0', 10) > 0;
    layer.innerHTML = '<div class="scrim' + (ph ? '' : ' clear') + '" data-act="close"></div><div class="' + (ph ? 'sheet tall ' : 'pop tall ') + kind + '" id="over" role="dialog" aria-label="' + label + '">' + (ph ? '<div class="grab"></div>' : '') +
      '<label class="sfield">' + IC('search', 18) + '<input id="sq" type="text" inputmode="search" enterkeyhint="go" placeholder="' + placeholder + '" aria-label="' + placeholder + '" autocomplete="off" autocapitalize="off" spellcheck="false">' +
      '<button class="ibtn sclear" data-act="sclear" aria-label="Clear the search" title="Clear" hidden>' + IC('x', 18) + '</button></label>' +
      '<div class="slist" id="sl" role="listbox" aria-label="' + label + '"></div>' + (foot ? '<div class="sfoot" id="sfoot"></div>' : '') + '</div>' +
      (sim ? '<div class="kbph" aria-hidden="true"></div>' : '');
    $('#sq').value = q0 || '';
    syncKb();
    if (ph) { enter($('#over'), [{ transform: 'translateY(100%)' }, { transform: 'none' }], 300); enter(layer.firstChild, [{ opacity: 0 }, { opacity: 1 }], 240); }
  }
  function modelFoot() {
    var r = rt(curConv), f = $('#sfoot'); if (!f) return;
    f.innerHTML = '<span class="sf-l" id="efl">Effort</span><div class="seg" role="radiogroup" aria-labelledby="efl">' + O.efforts.map(function (x) {
      return '<button role="radio" aria-checked="' + (x === r.effort) + '" data-effort="' + esc(x) + '">' + esc(x) + '</button>';
    }).join('') + '</div>';
  }
  function modelList() {
    var r = rt(curConv), sq = $('#sq'), q = sq.value, res = O.searchModels(q), h = '', n = 0;
    mitems = [];
    $('.sclear', layer).hidden = !q;
    function row(m, by) {
      var on = m.name === r.model, i = n++;
      mitems.push(m.name);
      return '<button class="opt' + (i === msel ? ' on' : '') + '" role="option" aria-selected="' + on + '" data-model="' + esc(m.name) + '" data-i="' + i + '"><span class="o-t">' + esc(m.name) + '</span>' + (by ? '<span class="by">' + esc(m.by) + '</span>' : '') + '<span class="ck">' + (on ? IC('check', 18, 2) : '') + '</span></button>';
    }
    if (res.flat) h = res.flat.length ? res.flat.map(function (m) { return row(m, true); }).join('') : '<div class="s-none">No model matches “' + esc(q.trim()) + '”</div>';
    else {
      h = '<div class="pop-h">Recent</div>' + res.recent.map(function (m) { return row(m, true); }).join('');
      res.groups.forEach(function (g) { h += '<div class="pop-h">' + esc(g.by) + '</div>' + g.models.map(function (m) { return row(m, false); }).join(''); });
    }
    $('#sl').innerHTML = h;
  }
  function buildModel() {
    var q0 = cur.q.get('mq') || '';
    buildTall('ms', 'Model and effort', 'Search models', q0, true);
    msel = q0.trim() ? 0 : -1; modelList(); modelFoot();
    if (!phone()) $('#sq').focus();
  }
  function pickModel(name) { rt(curConv).model = name; syncSend(); closeOver(); }
  function placeList() {
    var sq = $('#sq'), q = sq.value, list = O.places(q), h = '', n = 0, typed = !!q.trim();
    pitems = [];
    $('.sclear', layer).hidden = !q;
    function row(p) {
      var i = n++; pitems.push(p);
      return '<button class="opt pl' + (typed && i === psel ? ' on' : '') + '" role="option" data-place="' + i + '">' + FACE(p.bot, 20) + '<span class="o-t pth">' + pathHtml(p.label) + '</span>' + (p.sub ? '<span class="by">' + esc(p.sub) + '</span>' : '') + '</button>';
    }
    if (typed) h = list.length ? list.map(row).join('') : '<div class="s-none">No bot or project matches “' + esc(q.trim()) + '”</div>';
    else h = '<div class="pop-h">Recent</div>' + list.filter(function (p) { return p.recent; }).map(row).join('') + '<div class="pop-h">All</div>' + list.filter(function (p) { return !p.recent; }).map(row).join('');
    $('#sl').innerHTML = h;
  }
  function buildPlaces() { buildTall('ps', 'New session in', 'New session in…', '', false); psel = 0; placeList(); }
  function pickPlace(p) {
    var h = draftHash(p.bot, p.project);
    if (curConv === 'new') {   // from a draft: the typed text moves with it, and the old draft leaves the history
      var d = virt['new'], txt = rt('new').draft, nk = p.bot + ':' + (p.project || '');
      if (nk !== d.draftKey) { drafts[nk] = txt; drafts[d.draftKey] = ''; }
      if (stack.length > 1) { pendingSwap = h; window.history.back(); return; }
    }
    swap(h);
  }
  function tallMove(d) {
    var items = cur.view === 'places' ? pitems : mitems; if (!items.length) return;
    var i = cur.view === 'places' ? psel : msel;
    i = Math.max(0, Math.min(items.length - 1, i + d));
    if (cur.view === 'places') psel = i; else msel = i;
    $$('#sl .opt', layer).forEach(function (el, j) { el.classList.toggle('on', j === i); if (j === i) el.scrollIntoView({ block: 'nearest' }); });
  }
  function menuHtml(id) {
    var c = O.conv(id), b = O.bot(c.bot), bot = c.kind === 'botchat', can = O.canArchive(id);
    return '<div class="menu-h">' + FACE(b.id, 24) + '<span>' + esc(bot ? b.name : c.title) + '</span></div>' +
      '<button class="opt" data-m="open" data-id="' + id + '">' + IC('message-square', 18) + '<span>Open</span></button>' +
      (bot ? '<button class="opt" data-m="new" data-id="' + id + '">' + IC('plus', 18) + '<span>New session</span></button>' : '') +
      '<button class="opt" data-m="unread" data-id="' + id + '">' + IC(c.unread ? 'eye' : 'circle-dot', 18) + '<span>' + (c.unread ? 'Mark read' : 'Mark unread') + '</span></button>' +
      (bot ? '' : '<button class="opt" data-m="archive" data-id="' + id + '"' + (can ? '' : ' disabled') + '>' + IC('archive', 18) + '<span>Archive</span>' + (can ? '' : '<span class="by">' + esc(O.whyNotArchive(id)) + '</span>') + '</button>');
  }
  function buildOver(label, html, anchor) {
    var ph = phone();
    layer.innerHTML = '<div class="scrim' + (ph ? '' : ' clear') + '" data-act="close"></div><div class="' + (ph ? 'sheet' : 'pop') + '" id="over" role="dialog" aria-label="' + label + '">' + (ph ? '<div class="grab"></div>' : '') + '<div id="overin">' + html + '</div></div>';
    var el = $('#over');
    if (ph) {
      enter(el, [{ transform: 'translateY(100%)' }, { transform: 'none' }], 300);
      enter(layer.firstChild, [{ opacity: 0 }, { opacity: 1 }], 240);
    } else if (anchor) {
      var a = anchor.getBoundingClientRect();
      el.style.left = Math.max(12, Math.min(a.left - 4, window.innerWidth - el.offsetWidth - 12)) + 'px';
      el.style.bottom = (window.innerHeight - a.top + 8) + 'px';
      enter(el, [{ opacity: 0, transform: 'translateY(4px) scale(.98)' }, { opacity: 1, transform: 'none' }], 170);
    }
  }
  function renderLayer() {
    layer.innerHTML = '';
    if (cur.view === 'finder') return buildFinder(cur.q.get('q') || '');
    if (cur.view === 'places') return buildPlaces();
    var mid = cur.q.get('menu');
    if (mid && phone() && O.conv(mid) && !O.conv(mid).archived) return buildOver('Actions', menuHtml(mid), null);
    if (!curConv || cur.view === 'push') return;
    var r = rt(curConv);
    if (cur.q.get('details') === '1' && r.live) { scrollEnd(); buildOver('Recent steps', stepsHtml(r), $('#live')); }
    else if (cur.q.get('model') === '1' && $('#mchip')) buildModel();
  }

  // ---------------------------------------------------------------- finder
  function buildFinder(q0) {
    var ph = phone();
    layer.innerHTML = '<div class="scrim fd-scrim" data-act="close"></div><div class="fd" role="dialog" aria-label="Search"><div class="fd-in">' +
      '<button class="ibtn up" data-act="close" aria-label="Back" title="Back">' + IC('arrow-left', 22) + '</button>' + IC('search', 18) +
      '<input id="fq" type="text" placeholder="Search bot chats and sessions" aria-label="Search bot chats and sessions" autocomplete="off" spellcheck="false"></div>' +
      '<div class="fd-list" id="fl" role="listbox" aria-label="Results"></div>' +
      '<div class="fd-foot"><span><kbd>' + IC('arrow-up', 12, 2) + IC('arrow-down', 12, 2) + '</kbd>Move</span><span><kbd>↵</kbd>Open</span><span><kbd>Esc</kbd>Close</span></div></div>';
    var inp = $('#fq'); inp.value = q0; fsel = 0; renderResults();
    if (!ph || q0 === '') inp.focus();
    inp.setSelectionRange(q0.length, q0.length);
  }
  function renderResults() {
    var res = O.search($('#fq').value), h = '', n = 0;
    fitems = [];
    function row(c) {
      var bot = c.kind === 'botchat', b = O.bot(c.bot);
      fitems.push(c.id);
      return '<button class="fd-row' + (n === fsel ? ' on' : '') + '" role="option" aria-selected="' + (n === fsel) + '" data-fi="' + (n++) + '" data-conv="' + c.id + '">' +
        '<span class="ff">' + FACE(b.id, 20) + '</span>' +
        '<span class="ft"><span class="t">' + esc(bot ? b.name : c.title) + '</span>' + (bot ? '<span class="p pv1">' + esc(c.preview || '') + '</span>' : '<span class="p">' + pathHtml(O.path(c)) + '</span>') + '</span>' +
        '<span class="end">' + markOf(c) + '<span class="tm">' + esc(c.at) + '</span></span></button>';
    }
    if (res.botchats.length) h += '<div class="fd-g">Bot chats</div>' + res.botchats.map(row).join('');
    if (res.sessions.length) h += '<div class="fd-g">Sessions</div>' + res.sessions.map(row).join('');
    if (res.more.length) h += '<div class="fd-g">More</div>' + res.more.map(function (m) {
      var mb = O.bots.filter(function (x) { return x.name === String(m.where).split(' › ')[0]; })[0];
      return '<div class="fd-row dim"><span class="ff">' + FACE(mb ? mb.id : '', 20) + '</span><span class="ft"><span class="t">' + esc(m.title) + '</span><span class="p">' + pathHtml(m.where) + '</span></span><span class="end"><span class="why">' + esc(m.why) + '</span><span class="tm">' + esc(m.at) + '</span></span></div>';
    }).join('');
    $('#fl').innerHTML = h || '<div class="fd-none">No bot chat or session matches</div>';
  }
  function moveSel(d) {
    if (!fitems.length) return;
    fsel = Math.max(0, Math.min(fitems.length - 1, fsel + d));
    $$('.fd-row[data-fi]', layer).forEach(function (el) {
      var on = +el.getAttribute('data-fi') === fsel;
      el.classList.toggle('on', on); el.setAttribute('aria-selected', String(on));
      if (on) el.scrollIntoView({ block: 'nearest' });
    });
  }
  layer.addEventListener('input', function (e) {
    if (e.target.id === 'fq') { fsel = 0; renderResults(); $('#fl').scrollTop = 0; }
    if (e.target.id === 'sq') {
      if (cur.view === 'places') { psel = 0; placeList(); } else { msel = e.target.value.trim() ? 0 : -1; modelList(); }
      $('#sl').scrollTop = 0;
    }
  });
  layer.addEventListener('keydown', function (e) {
    if (e.target.id === 'sq') {
      if (e.key === 'ArrowDown') { e.preventDefault(); tallMove(1); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); tallMove(-1); }
      else if (e.key === 'Enter') {
        e.preventDefault();
        if (cur.view === 'places') { if (e.target.value.trim() && pitems[psel]) pickPlace(pitems[psel]); }
        else if (msel >= 0 && mitems[msel]) pickModel(mitems[msel]);
      }
      return;
    }
    if (e.target.id !== 'fq') return;
    if (e.key === 'ArrowDown') { e.preventDefault(); moveSel(1); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); moveSel(-1); }
    else if (e.key === 'Enter') { e.preventDefault(); if (fitems[fsel]) swap(hashFor(fitems[fsel])); }
  });
  layer.addEventListener('mousemove', function (e) {
    var t = e.target.closest('.fd-row[data-fi]'); if (!t || phone()) return;
    var i = +t.getAttribute('data-fi'); if (i !== fsel) { fsel = i; moveSel(0); }
  });
  layer.addEventListener('click', function (e) {
    if (lpGuard) { lpGuard = false; return; }   // the finger that opened the long-press sheet lifts: not a tap on the sheet
    var t = e.target.closest('[data-act], [data-conv], [data-model], [data-effort], button[data-m], [data-place]'); if (!t) return;   // body carries data-m too
    if (t.getAttribute('data-act') === 'close') return closeOver();
    if (t.getAttribute('data-act') === 'sclear') { var sq = $('#sq'); sq.value = ''; if (cur.view === 'places') { psel = 0; placeList(); } else { msel = -1; modelList(); } return; }
    if (t.hasAttribute('data-place')) return pickPlace(pitems[+t.getAttribute('data-place')]);
    if (t.hasAttribute('data-conv')) return swap(hashFor(t.getAttribute('data-conv')));
    if (t.hasAttribute('data-m')) {
      var mid = t.getAttribute('data-id'), ma = t.getAttribute('data-m');
      if (t.disabled) return;
      if (ma === 'open') return swap(hashFor(mid));
      if (ma === 'new') return swap(draftHash(O.conv(mid).bot, null));
      if (ma === 'unread') { O.setUnread(mid, !O.conv(mid).unread); renderNav(); return closeOver(); }
      closeOver(); doArchive(mid); return;
    }
    if (t.hasAttribute('data-model')) return pickModel(t.getAttribute('data-model'));
    if (t.hasAttribute('data-effort')) { rt(curConv).effort = t.getAttribute('data-effort'); modelFoot(); syncSend(); }
  });

  // ---------------------------------------------------------------- push: the Android notification shade (static)
  function renderPush() {
    var c = O.conv('s_mer377'), rq = O.request('s_mer377'), t = O.conv('c_orbit'), tb = O.bot('orbit');
    var d = new Date(Date.UTC(+O.now.slice(0, 4), +O.now.slice(5, 7) - 1, +O.now.slice(8, 10)));
    var date = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'][d.getUTCDay()] + ', ' + d.getUTCDate() + ' ' + ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'][d.getUTCMonth()];
    var sys = '<span class="sys-r"><i class="sys-sig"></i><i class="sys-bat"></i></span>';
    pushEl.innerHTML = '<div class="shade" role="region" aria-label="Android notification shade">' +
      '<div class="sh-bar"><span>' + NOW + '</span>' + sys + '</div>' +
      '<div class="sh-clock"><b>' + NOW + '</b><span>' + date + '</span></div>' +
      '<div class="qs" aria-hidden="true"><div>' + IC('bell', 18) + 'Do not disturb</div><div class="on">' + IC('smartphone', 18) + 'Auto-rotate</div><div>' + IC('zap', 18) + 'Battery saver</div><div>' + IC('monitor', 18) + 'Screen cast</div></div>' +
      '<div class="ntfs">' +
      '<div class="ntf" data-go="approval" role="group" aria-label="Ortzi notification: approval"><div class="ntf-h">' + FACE('orbit', 20) + '<span>Ortzi</span><i class="sep"></i><span class="pth">' + pathHtml(O.path(c)) + '</span><i class="sep"></i><span>' + esc(rq.waiting) + '</span>' + IC('chevron-down', 16) + '</div>' +
      '<div class="ntf-t">' + esc(rq.title) + '</div><div class="ntf-b cmd">' + esc(rq.command) + '</div><div class="ntf-b">' + esc(rq.reason) + '</div>' +
      '<div class="ntf-a"><button class="q" data-go="approval">' + esc(rq.actions[0]) + '</button><button data-go="approval">' + esc(rq.actions[2]) + '</button></div></div>' +
      '<div class="ntf" data-go="c?id=c_orbit" role="group" aria-label="Ortzi notification: reply"><div class="ntf-h">' + FACE('orbit', 20) + '<span>Ortzi</span><i class="sep"></i><span>' + esc(t.at) + '</span>' + IC('chevron-down', 16) + '</div>' +
      '<div class="ntf-t">' + esc(tb.name) + '</div><div class="ntf-b">' + esc(t.preview) + '</div>' +
      '<div class="ntf-a"><button data-go="c?id=c_orbit">Reply</button></div></div>' +
      '<div class="sh-foot" aria-hidden="true"><span>Manage</span><span>Clear all</span></div></div>' +
      '<div class="sh-gest" aria-hidden="true"><i></i></div></div>';
  }
  pushEl.addEventListener('click', function (e) { var t = e.target.closest('[data-go]'); if (t) go(t.getAttribute('data-go')); });

  // ---------------------------------------------------------------- keyboard, clock, boot
  doc.addEventListener('keydown', function (e) {
    var mod = e.metaKey || e.ctrlKey, k = e.key;
    if (mod && (k === 'k' || k === 'K')) { e.preventDefault(); if (cur.view === 'finder') closeOver(); else go('finder'); return; }
    if (k === 'Escape') {
      var esq = $('#sq', layer);
      if (esq && esq.value) { e.preventDefault(); esq.value = ''; if (cur.view === 'places') { psel = 0; placeList(); } else { msel = -1; modelList(); } return; }
      if (overlayOpen() || cur.q.get('voice') === '1') { e.preventDefault(); closeOver(); }
      return;
    }
    var typing = /^(INPUT|TEXTAREA)$/.test((e.target && e.target.tagName) || '');
    if (mod && !e.shiftKey && (k === 'z' || k === 'Z') && !typing && lastArch) { e.preventDefault(); undoArchive(); return; }
    if (!mod && !e.altKey && (k === 'e' || k === 'E') && !typing && !overlayOpen() && !phone()) {
      var fe = doc.activeElement && doc.activeElement.closest ? doc.activeElement.closest('.ses') : null;
      var eid = fe ? fe.getAttribute('data-conv') : (curConv && curConv !== 'new' && conv(curConv).kind === 'session' ? curConv : null);
      if (eid) { e.preventDefault(); archiveRow(eid, true); }
      return;
    }
    if (mod && /^[1-8]$/.test(k)) { e.preventDefault(); go(hashFor(O.bots[+k - 1].chat)); return; }
    if (mod && k === 'Enter' && curConv && !overlayOpen()) {
      var rq = O.request(curConv);
      if (rq && rq.type === 'approval' && !rt(curConv).answered) { e.preventDefault(); answer(RECEIPTS[2]); }
    }
  });
  setInterval(function () {
    Object.keys(R).forEach(function (id) { if (R[id].live) R[id].live.sec++; });
    var el = $('#live .el'); if (el && curConv && rt(curConv).live) el.textContent = fmtSec(rt(curConv).live.sec);
  }, 1000);
  window.addEventListener('hashchange', function () {
    var h = window.location.hash;
    if (replacing) { stack[stack.length - 1] = h; replacing = false; }
    else if (stack.length > 1 && stack[stack.length - 2] === h) stack.pop();
    else stack.push(h);
    if (pendingSwap) { var ps = pendingSwap; pendingSwap = null; if (h !== '#' + ps) { swap(ps); return; } }
    route();
  });
  var rz = null;
  window.addEventListener('resize', function () {
    if (window.innerWidth >= 700) { window.location.replace('../b/index.html' + window.location.hash); return; }   // one app, two layouts
    clearTimeout(rz); rz = setTimeout(function () { if (wasPhone !== phone()) route(true); else syncKb(); }, 80);
  });

  window.__ortzi = {
    view: function () { return cur.view; },
    conv: function () { return body.dataset.screen === 'conv' ? curConv : null; },
    state: function (id) { var c = conv(id); return c ? stateOf(c) : null; },
    place: function () { var d = virt['new']; return curConv === 'new' && d ? { bot: d.bot, project: d.project } : null; }
  };
  doc.getElementById('systime').textContent = NOW;
  route(true);
})();
