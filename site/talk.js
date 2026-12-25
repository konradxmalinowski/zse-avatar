// Konrad's room: he waits, and answers aloud when a question is clicked. Without this script the page lists the answers.
(function () {
  const scene = document.getElementById('scene');
  const idle = scene.querySelector('.idle');
  const answer = scene.querySelector('.answer');
  const phase = scene.querySelector('.phase');
  const dock = scene.querySelector('.dock');
  const state = scene.querySelector('.state');
  const stop = scene.querySelector('.stop');
  const motion = scene.querySelector('.motion');
  const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
  let turn = 0;

  const buttons = [...scene.querySelectorAll('article')].map((article) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = article.querySelector('h2').textContent;
    b.setAttribute('aria-pressed', 'false');
    b.addEventListener('click', () => ask(article, b));
    return b;
  });

  function rest() {
    turn++;
    answer.pause();
    scene.classList.remove('speaking');
    phase.textContent = scene.dataset.wait;
    stop.hidden = true;
    buttons.forEach((b) => b.setAttribute('aria-pressed', 'false'));
  }

  async function ask(article, button) {
    rest();
    const mine = turn;
    scene.querySelectorAll('article').forEach((a) => a.classList.toggle('shown', a === article));
    button.setAttribute('aria-pressed', 'true');
    answer.src = scene.dataset.film + article.dataset.answer + '.mp4';
    try {
      await answer.play();
      if (mine !== turn) return;
      scene.classList.add('speaking');
      phase.textContent = scene.dataset.talk;
      stop.hidden = false;
    } catch {
      if (mine === turn) rest(); // no film: the words are on the screen anyway
    }
  }

  answer.addEventListener('ended', rest);
  stop.addEventListener('click', () => { rest(); buttons[0].focus(); });
  dock.append(...buttons);
  dock.hidden = state.hidden = motion.hidden = false;
  scene.classList.add('live');

  const label = () => { motion.textContent = idle.paused ? motion.dataset.play : motion.dataset.stop; };
  idle.addEventListener('play', label);
  idle.addEventListener('pause', label);
  motion.addEventListener('click', () => { if (idle.paused) idle.play().catch(label); else idle.pause(); });
  if (!calm) idle.play().catch(label);

  // Offer the installer only when a release with one exists.
  const release = document.getElementById('release');
  fetch('https://api.github.com/repos/konradxmalinowski/zse-avatar/releases?per_page=20').then((r) => (r.ok ? r.json() : Promise.reject())).then((all) => {
    const newest = all.find((r) => !r.prerelease && /^v\d/.test(r.tag_name) && r.assets.some((a) => a.name.endsWith('-setup.exe')));
    if (!newest) {
      release.textContent = release.dataset.none;
      document.getElementById('windows').hidden = true;
      return;
    }
    const link = (text, href, name) => Object.assign(document.createElement('a'), { textContent: text, href, className: name });
    release.replaceChildren(
      link(`${release.dataset.get}, ${newest.tag_name.slice(1)}`, newest.assets.find((a) => a.name.endsWith('-setup.exe')).browser_download_url, 'button'),
      link(release.dataset.more, newest.html_url, ''));
  }).catch(() => {});

  if (!navigator.clipboard) return;
  document.querySelectorAll('[data-copy]').forEach((button) => {
    const text = button.textContent;
    const source = document.getElementById(button.dataset.copy);
    button.hidden = false;
    button.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(source.textContent);
        button.textContent = button.dataset.done;
      } catch {
        // The browser refused: leave the command selected, ready for Ctrl+C.
        getSelection().selectAllChildren(source);
        button.textContent = button.dataset.failed;
      }
      setTimeout(() => { button.textContent = text; }, 4000);
    });
  });
})();
