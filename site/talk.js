// Shows one recorded question at a time. Without this script the page lists all of them.
(function () {
  const talk = document.getElementById('talk');
  const ask = talk.querySelector('.ask');
  const answers = [...talk.querySelectorAll('.answers article')];

  const buttons = answers.map((article) => {
    const button = document.createElement('button');
    button.type = 'button';
    button.textContent = article.querySelector('h2').textContent;
    button.addEventListener('click', () => show(article));
    return button;
  });

  function show(chosen) {
    answers.forEach((article, i) => {
      article.classList.toggle('shown', article === chosen);
      buttons[i].setAttribute('aria-pressed', String(article === chosen));
    });
  }

  ask.append(...buttons);
  ask.hidden = false;
  talk.classList.add('live');
  show(answers[0]);

  // The portrait moves on its own, unless the visitor asked the system for less motion.
  const video = talk.querySelector('video');
  const motion = talk.querySelector('.motion');
  const label = () => { motion.textContent = video.paused ? motion.dataset.play : motion.dataset.stop; };
  video.addEventListener('play', label);
  video.addEventListener('pause', label);
  motion.addEventListener('click', () => { if (video.paused) video.play().catch(label); else video.pause(); });
  motion.hidden = false;
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches) video.play().catch(label);

  if (!navigator.clipboard) return;
  document.querySelectorAll('[data-copy]').forEach((button) => {
    const label = button.textContent;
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
      setTimeout(() => { button.textContent = label; }, 4000);
    });
  });
})();
