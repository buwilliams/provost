// Keyboard paging between slides, and a marker for the current part.
const slides = [...document.querySelectorAll('.slide')];
const links = [...document.querySelectorAll('.parts a')];
const count = document.getElementById('count');

function current() {
  const mid = window.scrollY + window.innerHeight / 2;
  let i = 0;
  slides.forEach((s, n) => { if (s.offsetTop <= mid) i = n; });
  return i;
}

function mark() {
  const i = current();
  const part = slides[i].dataset.part;
  links.forEach(a => a.classList.toggle('on', a.dataset.part === part));
  count.textContent = `${i + 1} / ${slides.length}`;
}

function go(step) {
  const i = Math.max(0, Math.min(slides.length - 1, current() + step));
  slides[i].scrollIntoView({ behavior: 'smooth' });
}

addEventListener('keydown', e => {
  if (e.altKey || e.ctrlKey || e.metaKey) return;
  if (['ArrowDown', 'ArrowRight', 'PageDown', ' '].includes(e.key)) { e.preventDefault(); go(1); }
  if (['ArrowUp', 'ArrowLeft', 'PageUp'].includes(e.key)) { e.preventDefault(); go(-1); }
});
addEventListener('scroll', mark, { passive: true });
addEventListener('resize', mark);
mark();
