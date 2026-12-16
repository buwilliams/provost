// Provost site: play the film loops only while they are on screen, zoom the HUD, reveal on scroll.
(() => {
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // looping clips from the film
  const loops = [...document.querySelectorAll('video.loop')];
  if (!still && 'IntersectionObserver' in window) {
    const io = new IntersectionObserver(es => es.forEach(e => { e.isIntersecting ? e.target.play().catch(() => {}) : e.target.pause(); }), { threshold: 0.25 });
    loops.forEach(v => io.observe(v));
  }

  // HUD examples
  const tabs = [...document.querySelectorAll('#hud .tabs button')], shot = document.getElementById('hud-shot'), title = document.getElementById('hud-title'), text = document.getElementById('hud-text');
  const shotVersion = new URL(shot.src).search;
  const shotURL = b => `assets/hud/${b.dataset.shot}.webp${shotVersion}`;
  const pick = b => {
    tabs.forEach(t => t.setAttribute('aria-selected', t === b ? 'true' : 'false'));
    const src = shotURL(b), im = new Image();
    im.onload = () => {
      if (b.getAttribute('aria-selected') !== 'true') return;
      shot.src = src; shot.alt = b.dataset.text;
      const screen = shot.parentElement;
      screen.scrollLeft = b.dataset.align === "right" ? screen.scrollWidth : 0;
      shot.classList.remove('zin'); void shot.offsetWidth;
      if (!still) shot.classList.add('zin');
    };
    im.src = src; title.textContent = b.dataset.title; text.textContent = b.dataset.text;
  };
  tabs.forEach((b, i) => {
    b.addEventListener('click', () => pick(b));
    b.addEventListener('keydown', e => { const d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key]; if (!d) return; e.preventDefault(); const n = tabs[(i + d + tabs.length) % tabs.length]; n.focus(); pick(n); });
  });
  addEventListener('load', () => setTimeout(() => tabs.slice(1).forEach(b => { new Image().src = shotURL(b); }), 1500));

  // the nerd slider: the same rail of tabs, changing a pane of text where the HUD's changes a picture
  const ntabs = [...document.querySelectorAll('#nerd .tabs button')], ntitle = document.getElementById('nerd-title'), ntext = document.getElementById('nerd-text');
  const npick = b => {
    ntabs.forEach(t => {
      const on = t === b, pane = document.getElementById(t.getAttribute('aria-controls'));
      t.setAttribute('aria-selected', on ? 'true' : 'false');
      pane.classList.remove('nin'); pane.classList.toggle('on', on);
      if (on) { pane.scrollLeft = 0; void pane.offsetWidth; if (!still) pane.classList.add('nin'); }
    });
    ntitle.textContent = b.dataset.title; ntext.textContent = b.dataset.text;
  };
  ntabs.forEach((b, i) => {
    b.addEventListener('click', () => npick(b));
    b.addEventListener('keydown', e => { const d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key]; if (!d) return; e.preventDefault(); const n = ntabs[(i + d + ntabs.length) % ntabs.length]; n.focus(); npick(n); });
  });

  // copy the one-line install
  const ci = document.getElementById('copy-install');
  if (ci) ci.addEventListener('click', async () => { try { await navigator.clipboard.writeText(document.getElementById('install-text').textContent); ci.textContent = 'Copied'; } catch (e) { ci.textContent = 'Select and copy'; } setTimeout(() => (ci.textContent = 'Copy'), 1800); });
  // copy the prompt for the agent
  const cp = document.getElementById('copy-prompt');
  if (cp) cp.addEventListener('click', async () => { try { await navigator.clipboard.writeText(document.getElementById('prompt-text').textContent); cp.textContent = 'Copied'; } catch (e) { cp.textContent = 'Select and copy'; } setTimeout(() => (cp.textContent = 'Copy'), 1800); });

  // underline the nav link of the section now in view
  const links = [...document.querySelectorAll('.nav nav a[href^="#"]')], secs = [...document.querySelectorAll('main section[id]')];
  let tick = false;
  const mark = () => {
    tick = false;
    const line = innerHeight * 0.35;
    let cur = null;
    secs.forEach(s => { if (s.getBoundingClientRect().top <= line) cur = s; });
    if (cur && innerHeight + scrollY >= document.documentElement.scrollHeight - 2 && document.getElementById('start')) cur = document.getElementById('start');
    links.forEach(a => { const on = !!cur && a.getAttribute('href') === '#' + cur.id; a.classList.toggle('here', on); on ? a.setAttribute('aria-current', 'true') : a.removeAttribute('aria-current'); });
  };
  addEventListener('scroll', () => { if (!tick) { tick = true; requestAnimationFrame(mark); } }, { passive: true });
  addEventListener('resize', mark);
  mark();

  // gentle reveal
  const rv = document.querySelectorAll('.band h2, .band .big, .clip-frame, .card, .notes li, .roles article, .part, .parcel, .hud-demo, .film-frame, .principles li, .banner-fig, .prompt');
  if (!still && 'IntersectionObserver' in window) {
    rv.forEach(el => el.classList.add('rv'));
    const io2 = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { e.target.classList.add('in'); io2.unobserve(e.target); } }), { threshold: 0.12, rootMargin: '0px 0px -6% 0px' });
    rv.forEach(el => io2.observe(el));
  }
})();
