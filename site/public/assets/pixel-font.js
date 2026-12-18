// Draws headings in a 5x7 pixel font (glyphs drawn for this site).
//
// Every element matching `h1, h2, .px-title` inside `[data-pixel-headings]`
// gets a crisp canvas rendering. The original text stays in the element,
// visually hidden, so screen readers, search, copy/paste and anchors keep
// working. Without JavaScript the CSS fallback (bold monospace capitals) shows.

const G = {
  A: ['.###.', '#...#', '#...#', '#####', '#...#', '#...#', '#...#'],
  B: ['####.', '#...#', '#...#', '####.', '#...#', '#...#', '####.'],
  C: ['.###.', '#...#', '#....', '#....', '#....', '#...#', '.###.'],
  D: ['####.', '#...#', '#...#', '#...#', '#...#', '#...#', '####.'],
  E: ['#####', '#....', '#....', '####.', '#....', '#....', '#####'],
  F: ['#####', '#....', '#....', '####.', '#....', '#....', '#....'],
  G: ['.###.', '#...#', '#....', '#.###', '#...#', '#...#', '.####'],
  H: ['#...#', '#...#', '#...#', '#####', '#...#', '#...#', '#...#'],
  I: ['###', '.#.', '.#.', '.#.', '.#.', '.#.', '###'],
  J: ['..###', '...#.', '...#.', '...#.', '#..#.', '#..#.', '.##..'],
  K: ['#...#', '#..#.', '#.#..', '##...', '#.#..', '#..#.', '#...#'],
  L: ['#....', '#....', '#....', '#....', '#....', '#....', '#####'],
  M: ['#...#', '##.##', '#.#.#', '#.#.#', '#...#', '#...#', '#...#'],
  N: ['#...#', '#...#', '##..#', '#.#.#', '#..##', '#...#', '#...#'],
  O: ['.###.', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'],
  P: ['####.', '#...#', '#...#', '####.', '#....', '#....', '#....'],
  Q: ['.###.', '#...#', '#...#', '#...#', '#.#.#', '#..#.', '.##.#'],
  R: ['####.', '#...#', '#...#', '####.', '#.#..', '#..#.', '#...#'],
  S: ['.####', '#....', '#....', '.###.', '....#', '....#', '####.'],
  T: ['#####', '..#..', '..#..', '..#..', '..#..', '..#..', '..#..'],
  U: ['#...#', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'],
  V: ['#...#', '#...#', '#...#', '#...#', '#...#', '.#.#.', '..#..'],
  W: ['#...#', '#...#', '#...#', '#.#.#', '#.#.#', '#.#.#', '.#.#.'],
  X: ['#...#', '#...#', '.#.#.', '..#..', '.#.#.', '#...#', '#...#'],
  Y: ['#...#', '#...#', '.#.#.', '..#..', '..#..', '..#..', '..#..'],
  Z: ['#####', '....#', '...#.', '..#..', '.#...', '#....', '#####'],
  0: ['.###.', '#...#', '#..##', '#.#.#', '##..#', '#...#', '.###.'],
  1: ['.#.', '##.', '.#.', '.#.', '.#.', '.#.', '###'],
  2: ['.###.', '#...#', '....#', '...#.', '..#..', '.#...', '#####'],
  3: ['####.', '....#', '....#', '.###.', '....#', '....#', '####.'],
  4: ['...#.', '..##.', '.#.#.', '#..#.', '#####', '...#.', '...#.'],
  5: ['#####', '#....', '####.', '....#', '....#', '#...#', '.###.'],
  6: ['.###.', '#....', '#....', '####.', '#...#', '#...#', '.###.'],
  7: ['#####', '....#', '...#.', '..#..', '.#...', '.#...', '.#...'],
  8: ['.###.', '#...#', '#...#', '.###.', '#...#', '#...#', '.###.'],
  9: ['.###.', '#...#', '#...#', '.####', '....#', '....#', '.###.'],
  '.': ['.', '.', '.', '.', '.', '.', '#'],
  ',': ['..', '..', '..', '..', '..', '.#', '#.'],
  ':': ['.', '#', '.', '.', '.', '#', '.'],
  ';': ['..', '.#', '..', '..', '..', '.#', '#.'],
  '!': ['#', '#', '#', '#', '#', '.', '#'],
  '?': ['.###.', '#...#', '....#', '...#.', '..#..', '.....', '..#..'],
  "'": ['#', '#', '.', '.', '.', '.', '.'],
  '"': ['#.#', '#.#', '...', '...', '...', '...', '...'],
  '-': ['....', '....', '....', '####', '....', '....', '....'],
  '–': ['....', '....', '....', '####', '....', '....', '....'],
  '—': ['.....', '.....', '.....', '#####', '.....', '.....', '.....'],
  '_': ['.....', '.....', '.....', '.....', '.....', '.....', '#####'],
  '+': ['.....', '..#..', '..#..', '#####', '..#..', '..#..', '.....'],
  '=': ['....', '....', '####', '....', '####', '....', '....'],
  '/': ['....#', '....#', '...#.', '..#..', '.#...', '#....', '#....'],
  '(': ['..#', '.#.', '#..', '#..', '#..', '.#.', '..#'],
  ')': ['#..', '.#.', '..#', '..#', '..#', '.#.', '#..'],
  '&': ['.##..', '#..#.', '#.#..', '.#...', '#.#.#', '#..#.', '.##.#'],
  '%': ['##..#', '##.#.', '...#.', '..#..', '.#...', '.#.##', '#..##'],
  '#': ['.#.#.', '#####', '.#.#.', '.#.#.', '#####', '.#.#.', '.....'],
  '→': ['.....', '..#..', '...#.', '#####', '...#.', '..#..', '.....'],
  '·': ['.', '.', '.', '#', '.', '.', '.'],
  '×': ['.....', '.....', '#...#', '.#.#.', '..#..', '.#.#.', '#...#'],
};

function glyph(ch) {
  if (ch === ' ') return { w: 3, rows: null };
  const g = G[ch] || G[ch.toUpperCase()];
  if (!g) return null; // characters without a glyph (e.g. backticks) are skipped
  return { w: g[0].length, rows: g };
}

function lineWidth(text) {
  let w = 0;
  for (const ch of text) {
    const g = glyph(ch);
    if (g) w += g.w + 1;
  }
  return Math.max(0, w - 1);
}

// Greedy word wrap, in font pixels.
function wrap(text, maxCols) {
  const words = text.trim().split(/\s+/);
  const lines = [];
  let line = '';
  for (const word of words) {
    const next = line ? line + ' ' + word : word;
    if (line && lineWidth(next) > maxCols) {
      lines.push(line);
      line = word;
    } else {
      line = next;
    }
  }
  if (line) lines.push(line);
  return lines;
}

const STYLES = {
  // [pixel size in CSS px, top colour, bottom colour, shadow]
  h1: [5, '#e9fffa', '#5ce1c3', '#0a0c16'],
  h2: [3, '#eef1ff', '#5ce1c3', '#0a0c16'],
  title: [4, '#e9fffa', '#5ce1c3', '#0a0c16'],
};

function render(el) {
  const kind = el.dataset.px || (el.tagName === 'H1' ? 'h1' : el.tagName === 'H2' ? 'h2' : 'title');
  const [unit, top, bottom, shadow] = STYLES[kind] || STYLES.title;
  const text = el.dataset.pxText;
  const avail = Math.max(60, el.clientWidth || el.parentElement.clientWidth);
  const lines = wrap(text, Math.floor(avail / unit) - 2);
  const cols = Math.max(...lines.map(lineWidth)) + 1;
  const rows = lines.length * 9 - 1;
  const dpr = Math.max(1, Math.round(window.devicePixelRatio || 1));
  const px = unit * dpr;

  let canvas = el.querySelector(':scope > canvas.px-canvas');
  if (!canvas) {
    canvas = document.createElement('canvas');
    canvas.className = 'px-canvas';
    canvas.setAttribute('aria-hidden', 'true');
    el.appendChild(canvas);
  }
  canvas.width = cols * px;
  canvas.height = rows * px;
  canvas.style.width = cols * unit + 'px';
  canvas.style.height = rows * unit + 'px';
  const ctx = canvas.getContext('2d');
  ctx.clearRect(0, 0, canvas.width, canvas.height);

  lines.forEach((line, li) => {
    const y0 = li * 9;
    for (const pass of [0, 1]) { // 0: drop shadow, 1: glyphs
      let x = 0;
      for (const ch of line) {
        const g = glyph(ch);
        if (!g) continue;
        if (g.rows) {
          g.rows.forEach((row, ry) => {
            for (let rx = 0; rx < row.length; rx++) {
              if (row[rx] !== '#') continue;
              ctx.fillStyle = pass === 0 ? shadow : ry < 3 ? top : ry < 4 ? mix(top, bottom) : bottom;
              const o = pass === 0 ? 1 : 0; // shadow one pixel down-right
              ctx.fillRect((x + rx + o) * px, (y0 + ry + o) * px, px, px);
            }
          });
        }
        x += g.w + 1;
      }
    }
  });
}

function mix(a, b) {
  const p = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const [x, y] = [p(a), p(b)];
  return '#' + x.map((v, i) => Math.round((v + y[i]) / 2).toString(16).padStart(2, '0')).join('');
}

function setup(el) {
  if (el.dataset.pxText) return;
  el.dataset.pxText = el.textContent.replace(/\s+/g, ' ').trim();
  const sr = document.createElement('span');
  sr.className = 'px-sr';
  while (el.firstChild) sr.appendChild(el.firstChild);
  el.appendChild(sr);
  el.classList.add('pxfont');
  render(el);
}

function all() {
  return document.querySelectorAll('[data-pixel-headings] h1, [data-pixel-headings] h2, [data-pixel-headings] .px-title');
}

all().forEach(setup);
let raf = 0;
addEventListener('resize', () => {
  cancelAnimationFrame(raf);
  raf = requestAnimationFrame(() => all().forEach(render));
});
