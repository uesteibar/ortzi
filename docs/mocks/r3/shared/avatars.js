/* Ortzi mocks · bot faces. Builders: read, do not edit.
   A static port of the shape + colour + eyes faces of Hermes Desktop
   (apps/desktop/src/plugins/hermes-bots/avatar.tsx, MIT, (c) Nous Research). Example avatars for the mock only.

   FACE(botOrId, size)  -> inline SVG string, `size` px square (default 44). The face is the shape: draw no box around it.
   FACE.raw(shape, color, size) -> the same for any shape and colour.
   FACE.shapes -> the shape names.

   Load after data.js:  <script src="../shared/avatars.js"></script>                                              */
(function () {
  var BODY = {
    circle:   '<circle cx="20" cy="20" r="17.5"/>',
    squircle: '<rect x="3" y="3" width="34" height="34" rx="11"/>',
    pill:     '<rect x="2" y="7" width="36" height="26" rx="13"/>',
    triangle: '<path d="M20 7 L34.5 32 L5.5 32 Z" stroke-width="5" stroke-linejoin="round"/>',
    hexagon:  '<path d="M20 5 L33 12.5 L33 27.5 L20 35 L7 27.5 L7 12.5 Z" stroke-width="4" stroke-linejoin="round"/>',
    cloud:    '<path d="M11 32 a7.5 7.5 0 0 1 -1 -14.9 A9.5 9.5 0 0 1 29 12.5 A7 7 0 0 1 30 32 Z"/>',
    drop:     '<path d="M20 3 C20 3 6 20 6 27 a14 13.5 0 0 0 28 0 C34 20 20 3 20 3 Z"/>'
  };
  // The eye line sits where each body is wide enough for two eyes.
  var EYE_Y = { circle: 17.2, squircle: 17.2, pill: 18.4, triangle: 24.4, hexagon: 17.6, cloud: 22, drop: 24.6 };

  function dark(hex) {
    var n = parseInt(String(hex).replace('#', ''), 16);
    if (isNaN(n)) return false;
    // Hermes flips at 110. The mock flips at 70, so mid-tone violet and red keep dark eyes, as in the reference.
    return 0.2126 * ((n >> 16) & 255) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255) < 70;
  }

  function raw(shape, color, size) {
    if (!BODY[shape]) shape = 'circle';
    size = size || 44;
    var y = EYE_Y[shape], d = dark(color);
    var eye = d ? 'rgba(236,228,210,.96)' : 'rgba(0,0,0,.85)';
    var hl = d ? 'rgba(0,0,0,.55)' : 'rgba(255,255,255,.88)';
    return '<svg class="face" data-shape="' + shape + '" width="' + size + '" height="' + size + '" viewBox="0 0 40 40" aria-hidden="true" focusable="false" style="display:block;flex:none">' +
      '<g fill="' + color + '" stroke="' + color + '" stroke-width="0">' + BODY[shape] + '</g>' +
      '<ellipse cx="15.4" cy="' + y + '" rx="2.2" ry="2.35" fill="' + eye + '"/>' +
      '<ellipse cx="24.6" cy="' + y + '" rx="2.2" ry="2.35" fill="' + eye + '"/>' +
      '<circle cx="14.8" cy="' + (y - 0.7) + '" r="0.65" fill="' + hl + '"/>' +
      '<circle cx="24" cy="' + (y - 0.7) + '" r="0.65" fill="' + hl + '"/>' +
      '</svg>';
  }

  function FACE(bot, size) {
    if (typeof bot === 'string') bot = (window.ORTZI && window.ORTZI.bot(bot)) || null;
    var f = (bot && bot.face) || { shape: 'circle', color: '#9b9ba1' };
    return raw(f.shape, f.color, size);
  }
  FACE.raw = raw;
  FACE.shapes = Object.keys(BODY);
  window.FACE = FACE;
})();
