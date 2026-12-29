/* Ortzi mocks · review switcher. Not part of the product. Builders: read, do not edit.
   Each direction sets window.REVIEW = { dir: 'a' | 'b' } before this script.
   It shows nothing inside an iframe (the hub and the phone frame embed the pages). */
(function () {
  if (window.self !== window.top) return;
  if (window.innerWidth < 700) return;   // round 2: nothing on a real phone, it covered a button
  var dir = (window.REVIEW && window.REVIEW.dir) || 'a';
  var VIEWS = [['home', 'Home'], ['bot?id=civic', 'A bot with no sessions'], ['new?bot=orbit&project=p_meridian', 'New session'], ['places', 'New session in\u2026'],
    ['home?folded=1', 'Projects collapsed'], ['chat', 'Chat, with a steer'], ['chat?model=1', 'Model picker'], ['approval', 'Approval'], ['question', 'Question'], ['finder', 'Finder']];

  function view() { var h = location.hash.replace(/^#/, '') || 'home'; for (var i = 0; i < VIEWS.length; i++) if (VIEWS[i][0] === h) return h; return h.split('?')[0]; }
  function label(list, key) { for (var i = 0; i < list.length; i++) if (list[i][0] === key) return list[i][1]; return key; }

  var css = document.createElement('style');
  css.textContent =
    '.rvw{position:fixed;right:0;top:50%;transform:translateY(-50%);z-index:2147483000;font:500 12px/1.3 system-ui,sans-serif;color:#141414;opacity:.45;transition:opacity .15s}.rvw:hover,.rvw.rvw-open{opacity:1}' +
    '.rvw-chip{display:flex;align-items:center;justify-content:center;width:18px;height:52px;padding:0;border-radius:9px 0 0 9px;background:#141414;color:#fff;cursor:pointer;border:0;font:inherit}.rvw-chip b,.rvw-chip span{display:none}' +
    '.rvw-chip i{font-style:normal;opacity:.8;font-size:10px}' +
    '.rvw-pop{position:absolute;right:26px;top:50%;transform:translateY(-50%);width:250px;padding:8px;border-radius:12px;background:#fff;border:1px solid #e7e7e7;box-shadow:0 12px 32px rgba(0,0,0,.16);display:none}' +
    '.rvw.rvw-open .rvw-pop{display:block}' +
    '.rvw-h{padding:6px 8px 4px;font-size:11px;color:#8b8b8b}' +
    '.rvw-pop a{display:block;padding:6px 8px;border-radius:7px;color:#141414;text-decoration:none}' +
    '.rvw-pop a:hover{background:#f3f3f3}.rvw-pop a.rvw-on{background:#141414;color:#fff}' +
    '@media (max-width:700px){.rvw{left:auto;right:0;bottom:45%}.rvw-chip{height:34px;padding:0 8px;border-radius:10px 0 0 10px}.rvw-chip span{display:none}.rvw-pop{left:auto;right:8px;bottom:-60px}}';
  document.head.appendChild(css);

  var root = document.createElement('div'); root.className = 'rvw';
  root.innerHTML = '<div class="rvw-pop"></div><button class="rvw-chip" type="button" aria-label="Review switcher"><b></b><span></span><i>◂</i></button>';
  var pop = root.firstChild, chip = root.lastChild;

  function paint() {
    var v = view();
    chip.querySelector('b').textContent = 'Ortzi';
    chip.querySelector('span').textContent = label(VIEWS, v);
    var h = '<div class="rvw-h">Screen</div>';
    VIEWS.forEach(function (x) { h += '<a class="' + (x[0] === v ? 'rvw-on' : '') + '" href="#' + x[0] + '">' + x[1] + '</a>'; });
    h += '<div class="rvw-h">Review</div><a href="../index.html">All screens on one page</a>';
    pop.innerHTML = h;
  }
  chip.addEventListener('click', function (e) { e.stopPropagation(); root.classList.toggle('rvw-open'); });
  document.addEventListener('click', function (e) { if (!root.contains(e.target)) root.classList.remove('rvw-open'); });
  pop.addEventListener('click', function () { root.classList.remove('rvw-open'); });
  window.addEventListener('hashchange', paint);
  function mount() { document.body.appendChild(root); paint(); }
  if (document.body) mount(); else document.addEventListener('DOMContentLoaded', mount);
})();
