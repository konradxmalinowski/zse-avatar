// ZSE avatar client: WebRTC (avatar video + voice) + WebSocket (microphone up, events down).
// URL options: ?tryb=auto (hands-free VAD instead of push-to-talk), ?kiosk=1 (no side panel),
//              ?embed=1 (no top bar), ?server=https://host:8010, ?stun=stun:host:3478, ?badge=tekst
(() => {
  const $ = (id) => document.getElementById(id);
  const q = new URLSearchParams(location.search);
  if (q.get('embed') === '1') document.body.classList.add('embed');
  if (q.get('kiosk') === '1') {
    document.body.classList.add('kiosk');
    // kiosk: type and controls grow with the screen height (read from 1 to 2 m); Full HD = 1x, capped at 1.3x
    const scale = () => document.documentElement.style.setProperty('--s', String(Math.min(1.3, Math.max(1, innerHeight / 1080))));
    scale(); addEventListener('resize', scale);
  }
  // ?badge= is plain text (textContent), control characters stripped, capped at 40 characters.
  const badgeText = (q.get('badge') || '').replace(/[\u0000-\u001f\u007f-\u009f]/g, '').trim().slice(0, 40);
  if (badgeText) $('badge').textContent = badgeText;
  // Avatar name: one place to rename. The download filename uses the instrumental case ("z Konradem").
  const AVATAR_NAME = 'Konrad';
  const SAVE_FILENAME = 'rozmowa-z-konradem-zse.txt';
  // ?server= is honoured only for the page's own origin or an origin listed in <meta name="zse-allowed-servers"
  // content="https://a,https://b"> (empty by default); anything else falls back to the same origin.
  const BASE = (() => {
    const raw = q.get('server');
    if (!raw) return '';
    let origin = '';
    try { const u = new URL(raw, location.href); if (/^https?:$/.test(u.protocol)) origin = u.origin; } catch (e) { /* invalid URL */ }
    const meta = document.querySelector('meta[name="zse-allowed-servers"]');
    const allowed = ((meta && meta.content) || '').split(',').map((s) => s.trim().replace(/\/+$/, '')).filter(Boolean);
    if (origin && (origin === location.origin || allowed.includes(origin))) return origin === location.origin ? '' : origin;
    console.warn('Ignoring ?server=: origin not allowed, using the page origin.');
    return '';
  })();
  // ?stun= accepts only plain stun: URLs; turn:/turns: (which carry credentials) and anything else are ignored.
  const STUN = /^stun:[^\s,]+$/i.test(q.get('stun') || '') ? q.get('stun') : '';
  if (q.get('stun') && !STUN) console.warn('Ignoring ?stun=: only stun: URLs are accepted.');
  const AUTO = q.get('tryb') === 'auto';
  const IDLE_RESET_MS = (+q.get('reset') || 120) * 1000;
  const IDLE_WARN_MS = Math.min(10000, IDLE_RESET_MS / 2);
  // ?zachecaj=SECONDS (kiosk, push-to-talk only): while nobody talks, the avatar invites passers-by every SECONDS and the
  // session stays open (the previous visitor's conversation is cleared instead of returning to the start screen).
  const ATTRACT_S = +q.get('zachecaj') || 0;
  const ATTRACT_MS = !AUTO && ATTRACT_S > 0 ? Math.max(20, ATTRACT_S) * 1000 : 0;
  let lastAttract = 0;

  const STATE_LABEL = {
    idle: 'wirtualny ambasador', listening: AUTO ? 'Słucham…' : 'czekam na pytanie',
    hearing: 'Słyszę Cię…', transcribing: 'Rozpoznaję…', thinking: 'Myślę…', speaking: 'Mówię…', connecting: 'Łączę…',
  };
  const SUGGESTIONS = ['Jakie kierunki mogę wybrać?', 'Kim był Stanisław Staszic?', 'Jak się zapisać do szkoły?',
                       'Czym zajmuje się technik robotyk?', 'Czy są wyjazdy za granicę?', 'Kiedy jest Dzień Patrona?'];

  let pc = null, ws = null, ctx = null, micStream = null, node = null, micReady = null, micSrc = null;
  let micOn = true, held = false, botBubble = null, lastActivity = Date.now(), state = 'idle', idleTimer = null, idleWarnOn = false;
  let holdPeak = 0, holdStart = 0, gen = 0, retries = 0, restartTimer = null, dropTimer = null;
  const MIC_KEY = 'zse-mic';
  const store = { get(k) { try { return localStorage.getItem(k); } catch (e) { return null; } },
                  set(k, v) { try { localStorage.setItem(k, v); } catch (e) {} } };
  const transcript = [];
  $('video').addEventListener('playing', () => { $('video').hidden = false; });

  function setState(s) {
    state = s;
    paintState();
    $('stopTalkBtn').classList.toggle('off', !(s === 'speaking' || s === 'thinking'));   // keeps its slot so the talk button does not jump
    if (s !== 'listening' && s !== 'idle') touch();
  }
  // While the talk button is held in push-to-talk mode the name tag follows the local audio, not the last server state.
  function paintState() {
    const live = held && !AUTO;
    const s = live ? (holdPeak > 0.0005 ? 'hearing' : 'listening') : state;
    const label = live && s === 'listening' ? 'Słucham…' : STATE_LABEL[s] || s;
    $('nametag').dataset.s = s;
    if ($('statusText').textContent !== label) $('statusText').textContent = label;
  }
  function touch() { lastActivity = Date.now(); hideIdleWarn(); }
  function showIdleWarn(sec) {
    $('idleSecs').textContent = sec;
    if (idleWarnOn) return;
    idleWarnOn = true; $('idleWarn').hidden = false;
  }
  function hideIdleWarn() {
    if (!idleWarnOn) return;
    idleWarnOn = false; $('idleWarn').hidden = true;
  }
  function syncSave() { $('saveBtn').disabled = !transcript.length; }
  function addMsg(kind, text) {
    const el = document.createElement('div');
    el.className = 'msg ' + kind;
    el.textContent = text;
    $('log').appendChild(el);
    $('log').scrollTop = $('log').scrollHeight;
    return el;
  }
  // Subtitles stay in the bottom third of the video (the mouth must stay visible), at most 3 lines. A sentence
  // that does not fit is shown in parts, paced like speech (~14 characters per second), so nothing is cut off.
  const CHARS_PER_S = 14;
  let subTimers = [];
  function subChunks(text) {
    const el = $('subA');
    const fs = parseFloat(getComputedStyle(el).fontSize) || 18;
    const perLine = Math.max(16, Math.floor(el.clientWidth / (fs * 0.53)));
    const max = Math.floor(perLine * 3 * 0.92);
    if (text.length <= max) return [text];
    // split at the best break before `max` characters: prefer after . ! ? , ; : , else the last space
    const out = []; let rest = text.trim();
    while (rest.length > max) {
      const win = rest.slice(0, max + 1);
      let cut = -1;
      for (const re of [/[.!?…]\s/g, /[,;:]\s/g]) {
        let m; while ((m = re.exec(win))) if (m.index + 1 >= max * 0.45) cut = m.index + 1;
        if (cut > 0) break;
      }
      if (cut < 0) {
        cut = win.lastIndexOf(' ');
        // do not leave a one/two-letter word ("w", "i", "na") hanging at the end of a part
        const prev = rest.lastIndexOf(' ', cut - 1);
        if (prev > max * 0.45 && cut - prev <= 3) cut = prev;
      }
      if (cut <= 0) cut = max;
      out.push(rest.slice(0, cut).trim()); rest = rest.slice(cut).trim();
    }
    if (rest) out.push(rest);
    return out;
  }
  function setAnswer(text) {
    subTimers.forEach(clearTimeout); subTimers = [];
    const chunks = text ? subChunks(text) : [''];
    let t = 0;
    chunks.forEach((c, i) => {
      if (i === 0) $('subA').textContent = c;
      else subTimers.push(setTimeout(() => { $('subA').textContent = c; }, t));
      t += c.length / CHARS_PER_S * 1000;
    });
  }

  function showSubs(question, answer) {
    $('subs').hidden = false;
    if (question !== undefined) $('subQ').textContent = question ? '„' + question + '”' : '';
    if (answer !== undefined) setAnswer(answer);
  }
  function hint(text) {
    $('pttLabel').textContent = text;
    clearTimeout(hint.t);
    hint.t = setTimeout(() => { if (!held) resetPttLabel(); }, 3500);
  }
  function resetPttLabel() {
    $('pttLabel').innerHTML = AUTO ? 'Mów śmiało, słucham' : 'Przytrzymaj i mów <kbd>spacja</kbd>';
  }
  function setStartNote(text) { $('startNote').textContent = text || ''; }
  function userError(pl, detail) { const e = new Error(detail); e.pl = pl; return e; }
  function send(obj) { if (ws && ws.readyState === 1) ws.send(JSON.stringify(obj)); }

  function onEvent(ev) {
    switch (ev.type) {
      case 'state': setState(ev.state); break;
      case 'user':
        botBubble = null;
        addMsg('user', ev.text);
        transcript.push(['Ty', ev.text]); syncSave();
        showSubs(ev.text, '');
        break;
      case 'avatar':          // sentence that is being spoken right now -> live subtitles
        if (ev.status === 'start' && ev.text) {
          if (!botBubble) { botBubble = addMsg('bot', ''); transcript.push([AVATAR_NAME, '']); syncSave(); }
          botBubble.textContent += (botBubble.textContent ? ' ' : '') + ev.text;
          transcript[transcript.length - 1][1] = botBubble.textContent;
          $('log').scrollTop = $('log').scrollHeight;
          showSubs(undefined, ev.text);
          touch();
        }
        break;
      case 'interrupted':
        if (botBubble) botBubble.classList.add('cut');
        botBubble = null;
        showSubs(undefined, '');
        break;
      case 'not_heard': hint('Nie usłyszałem. Przytrzymaj dłużej i mów wyraźnie.'); break;
      case 'error': addMsg('sys', ev.text); hint('Coś poszło nie tak. Spróbuj jeszcze raz.'); break;
    }
  }

  async function waitIce(pc) {
    if (pc.iceGatheringState === 'complete') return;
    await new Promise((res) => {
      const t = setTimeout(res, 2000);
      pc.addEventListener('icegatheringstatechange', () => { if (pc.iceGatheringState === 'complete') { clearTimeout(t); res(); } });
    });
  }

  async function start() {
    clearTimeout(restartTimer);
    const my = ++gen;
    setStartNote('');
    $('startBtn').disabled = true;
    $('startBtn').textContent = 'Łączę…';
    touch();
    micReady = openMic(store.get(MIC_KEY))
      .then(async (s) => {
        if (my !== gen) { s.getTracks().forEach((t) => t.stop()); return false; }
        micStream = s;
        try { await ensureLiveMic(); } catch (e) { console.warn('mic check', e); }
        return my === gen;
      })
      .catch(() => {
        if (my === gen) {
          const typing = $('textInput').offsetParent !== null;
          showMicWarn('Brak dostępu do mikrofonu. Sprawdź, czy przeglądarka ma na niego zgodę. ' +
                      (typing ? 'Możesz też wpisać pytanie w panelu obok.' : 'Możesz też kliknąć gotowe pytanie.'));
        }
        return false;
      });

    const conn = pc = new RTCPeerConnection(STUN ? { iceServers: [{ urls: STUN }] } : {});
    pc.addTransceiver('video', { direction: 'recvonly' });
    pc.addTransceiver('audio', { direction: 'recvonly' });
    pc.addEventListener('track', (e) => {
      const v = $('video');
      if (v.srcObject !== e.streams[0]) v.srcObject = e.streams[0];
      v.play().catch(() => {});
    });
    pc.addEventListener('connectionstatechange', () => {
      if (pc !== conn) return;
      const st = conn.connectionState;
      clearTimeout(dropTimer);
      if (st === 'connected') retries = 0;
      else if (st === 'failed') connectionLost();
      else if (st === 'disconnected') {
        dropTimer = setTimeout(() => { if (pc === conn && conn.connectionState === 'disconnected') connectionLost(); }, 4000);
      }
    });
    await conn.setLocalDescription(await conn.createOffer());
    await waitIce(conn);
    if (pc !== conn) return;
    let r;
    try {
      r = await fetch(BASE + '/offer', {
        method: 'POST', headers: { 'Content-Type': 'application/json' }, signal: AbortSignal.timeout(15000),
        body: JSON.stringify({ sdp: conn.localDescription.sdp, type: conn.localDescription.type }),
      });
    } catch (e) { throw userError('Serwer avatara nie odpowiada. Spróbuj za chwilę.', e && e.message); }
    if (!r.ok) throw userError('Serwer avatara jest teraz niedostępny. Spróbuj za chwilę.', 'offer HTTP ' + r.status);
    const answer = await r.json();
    if (!answer.sdp) throw userError('Serwer avatara jest teraz zajęty. Spróbuj za chwilę.', answer.msg || 'offer without sdp');
    if (pc !== conn) return;
    await conn.setRemoteDescription(answer);
    if (pc !== conn) return;

    const sock = ws = new WebSocket((BASE || location.origin).replace(/^http/, 'ws') + '/zse/ws?sessionid=' + encodeURIComponent(answer.sessionid));
    sock.binaryType = 'arraybuffer';
    sock.onmessage = (m) => {
      let ev;
      try { ev = JSON.parse(m.data); } catch (e) { return; }
      if (ev && typeof ev === 'object') onEvent(ev);
    };
    sock.onclose = () => {
      if (ws !== sock) return;
      addMsg('sys', 'Połączenie z serwerem zakończone.');
      connectionLost();
    };
    sock.onopen = async () => {
      send({ type: 'mode', mode: AUTO ? 'auto' : 'ptt' });
      send({ type: 'mic', on: false });
      send({ type: 'greet' });
      if (await micReady && ws === sock && sock.readyState === 1) {
        await startMic();
        send({ type: 'mic', on: true });
        $('micBtn').hidden = !AUTO;
      } else if (ws === sock) {
        $('pttWrap').hidden = true;
      }
    };

    $('startOverlay').hidden = true;
    document.body.classList.add('started');
    $('controls').hidden = false;
    $('chips').hidden = false;
    $('textInput').disabled = $('sendBtn').disabled = false;
    resetPttLabel();
    if (document.activeElement === $('startBtn')) $('pttBtn').focus({ preventScroll: true });
    idleTimer = setInterval(checkIdle, 1000);
  }

  async function startMic() {
    const c = ctx = new AudioContext();
    await c.audioWorklet.addModule('mic-worklet.js');
    if (ctx !== c) return;
    node = new AudioWorkletNode(c, 'mic-processor');
    node.port.onmessage = (e) => {
      if (e.data instanceof ArrayBuffer) {
        if (micOn && ws && ws.readyState === 1) ws.send(e.data);
      } else if (e.data && typeof e.data.level === 'number') {
        const l = e.data.level;
        $('meterBar').style.width = Math.min(100, Math.sqrt(l) * 300) + '%';
        if (held) { holdPeak = Math.max(holdPeak, l); paintState(); }
      }
    };
    connectMic();
  }
  function connectMic() {
    try { micSrc && micSrc.disconnect(); } catch (e) {}
    micSrc = ctx.createMediaStreamSource(micStream);
    micSrc.connect(node);
  }

  // A virtual microphone (AudioRelay, Iriun) that is not connected delivers digital silence (exactly 0), so the avatar hears nothing.
  async function openMic(deviceId) {   // async: without HTTPS or localhost navigator.mediaDevices is undefined
    const audio = { echoCancellation: true, noiseSuppression: true, autoGainControl: true, channelCount: 1 };
    if (!deviceId) return navigator.mediaDevices.getUserMedia({ audio });
    return navigator.mediaDevices.getUserMedia({ audio: { ...audio, deviceId: { exact: deviceId } } })
      .catch(() => navigator.mediaDevices.getUserMedia({ audio }));   // saved device unplugged -> default
  }
  async function peakOf(stream, ms = 700) {
    const c = new AudioContext();
    try {
      await c.resume();
      const an = c.createAnalyser(); an.fftSize = 2048;
      c.createMediaStreamSource(stream).connect(an);
      const buf = new Float32Array(2048); let peak = 0; const t0 = performance.now();
      while (performance.now() - t0 < ms) {
        await new Promise((r) => setTimeout(r, 50));
        an.getFloatTimeDomainData(buf);
        for (let i = 0; i < buf.length; i++) peak = Math.max(peak, Math.abs(buf[i]));
      }
      return peak;
    } finally { c.close(); }
  }
  const SILENT = 1e-5;
  function micLabel(s) { const t = s && s.getAudioTracks()[0]; return (t && t.label) || 'mikrofon'; }
  async function ensureLiveMic() {
    const g = gen;
    if (await peakOf(micStream) > SILENT) { hideMicWarn(); await fillMicList(); return; }
    const current = micStream.getAudioTracks()[0].getSettings().deviceId;
    const devs = (await navigator.mediaDevices.enumerateDevices())
      .filter((d) => d.kind === 'audioinput' && d.deviceId !== current && !['default', 'communications'].includes(d.deviceId));
    for (const d of devs) {
      let s = null;
      try { s = await openMic(d.deviceId); } catch (e) { continue; }
      const live = await peakOf(s) > SILENT;
      if (g !== gen) { s.getTracks().forEach((t) => t.stop()); return; }
      if (live) {
        addMsg('sys', `Mikrofon „${micLabel(micStream)}” nie daje dźwięku. Przełączam na „${micLabel(s)}”.`);
        micStream.getTracks().forEach((t) => t.stop());
        micStream = s; store.set(MIC_KEY, d.deviceId);
        hideMicWarn(); await fillMicList(); return;
      }
      s.getTracks().forEach((t) => t.stop());
    }
    await fillMicList();
    showMicWarn(`Mikrofon „${micLabel(micStream)}” nie przesyła dźwięku. Podłącz mikrofon (albo uruchom aplikację ` +
                `mikrofonu w telefonie) i wybierz go z listy obok przycisku. Możesz też kliknąć gotowe pytanie.`);
  }
  async function fillMicList() {
    const sel = $('micSelect');
    const devs = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'audioinput');
    const current = micStream && micStream.getAudioTracks()[0].getSettings().deviceId;
    sel.innerHTML = '';
    devs.filter((d) => !['default', 'communications'].includes(d.deviceId) || devs.length === 1).forEach((d, i) => {
      const o = document.createElement('option');
      o.value = d.deviceId; o.textContent = d.label || `Mikrofon ${i + 1}`;
      if (d.deviceId === current) o.selected = true;
      sel.appendChild(o);
    });
    $('micPick').hidden = devs.length < 1;
  }
  async function switchMic(deviceId) {
    let s;
    try { s = await openMic(deviceId); } catch (e) { showMicWarn('Nie mogę otworzyć tego mikrofonu.'); return; }
    micStream && micStream.getTracks().forEach((t) => t.stop());
    micStream = s; store.set(MIC_KEY, deviceId);
    if (ctx && node) connectMic();
    if (await peakOf(s) > SILENT) hideMicWarn();
    else showMicWarn(`Mikrofon „${micLabel(s)}” też nie przesyła dźwięku. Sprawdź, czy jest podłączony i włączony.`);
  }
  function showMicWarn(text) { $('micWarn').textContent = text; $('micWarn').hidden = false; $('micPick').classList.add('alert'); }
  function hideMicWarn() { $('micWarn').hidden = true; $('micPick').classList.remove('alert'); }
  $('micSelect').onchange = (e) => { switchMic(e.target.value); e.target.blur(); };

  function end() {
    gen++;
    clearInterval(idleTimer);
    hideIdleWarn();
    clearTimeout(restartTimer);
    clearTimeout(dropTimer);
    try { ws && ws.close(); } catch (e) {}
    try { pc && pc.close(); } catch (e) {}
    try { micStream && micStream.getTracks().forEach((t) => t.stop()); } catch (e) {}
    try { ctx && ctx.close(); } catch (e) {}
    ws = pc = ctx = micStream = node = micSrc = null;
    hideMicWarn(); $('micPick').hidden = true; $('meterBar').style.width = '0';
    $('video').srcObject = null; $('video').hidden = true;
    $('startOverlay').hidden = false;
    document.body.classList.remove('started');
    $('startBtn').disabled = false; $('startBtn').textContent = 'Porozmawiaj ze mną';
    $('controls').hidden = $('chips').hidden = $('subs').hidden = true;
    $('pttWrap').hidden = false;
    $('textInput').disabled = $('sendBtn').disabled = true;
    $('log').innerHTML = '';
    const fa = document.activeElement;   // a focused control that was just hidden would drop focus to the page
    if (!fa || fa === document.body || fa.closest('#controls, #chips, aside, #idleWarn')) $('startBtn').focus({ preventScroll: true });
    transcript.length = 0; syncSave();
    botBubble = null; micOn = true; held = false;
    setState('idle');
  }
  function restart() { end(); restartTimer = setTimeout(() => start().catch(fail), 2000); }
  function fail(e) {
    console.warn('connection failed', e);
    end();
    setStartNote((e && e.pl) || 'Nie udało się połączyć. Spróbuj ponownie za chwilę.');
  }
  // One automatic retry per session; after that show the start screen instead of looping.
  function connectionLost() {
    if (retries >= 1) { fail(userError('Połączenie z serwerem nie wraca. Naciśnij „Porozmawiaj ze mną”, żeby spróbować jeszcze raz.', 'connection lost after retry')); return; }
    retries++;
    restart();
    setStartNote('Połączenie przerwane. Łączę ponownie…');
  }

  // Attract mode: the next visitor must not see the previous conversation, but the session stays connected.
  function clearConversation() {
    if (!transcript.length) return;
    $('log').innerHTML = '';
    transcript.length = 0; syncSave();
    botBubble = null;
    showSubs('', '');
    $('subs').hidden = true;
  }

  // Kiosk: back to the start screen after inactivity, so the next visitor starts fresh.
  function checkIdle() {
    if (held || !(state === 'listening' || state === 'idle')) { hideIdleWarn(); return; }
    if (ATTRACT_MS) {
      const now = Date.now();
      if (now - lastActivity >= ATTRACT_MS && now - lastAttract >= ATTRACT_MS) {
        clearConversation();
        lastAttract = now;
        send({ type: 'attract' });
      }
      return;
    }
    const left = IDLE_RESET_MS - (Date.now() - lastActivity);
    if (left <= 0) end();
    else if (left <= IDLE_WARN_MS) showIdleWarn(Math.ceil(left / 1000));
    else hideIdleWarn();
  }

  function pttDown(e) {
    if (e) e.preventDefault();
    if (held || !ws || !micStream) return;
    held = true; touch(); holdPeak = 0; holdStart = performance.now();
    paintState();
    $('pttBtn').classList.add('held');
    $('pttLabel').textContent = 'Mów, a gdy skończysz, puść';
    showSubs('', '');
    send({ type: 'ptt_down' });
  }
  function pttUp(e) {
    if (e) e.preventDefault();
    if (!held) return;
    held = false; touch();
    paintState();
    $('pttBtn').classList.remove('held');
    resetPttLabel();
    const sock = ws, tap = performance.now() - holdStart < 600;
    setTimeout(() => {   // 250 ms delay keeps the last syllable
      if (ws !== sock || held) return;   // held: pressed again within the delay, that press owns the next ptt_up
      send({ type: 'ptt_up' });
      if (tap) hint('Przytrzymaj przycisk dłużej, mów i dopiero wtedy puść.');
      else if (holdPeak < 0.0005) {
        showMicWarn(`Nie dociera żaden dźwięk z mikrofonu „${micLabel(micStream)}”. Sprawdź, czy jest włączony, ` +
                    `albo wybierz inny z listy obok przycisku.`);
      } else if (!$('micWarn').hidden) hideMicWarn();
    }, 250);
  }
  const ptt = $('pttBtn');
  ptt.addEventListener('pointerdown', (e) => { ptt.setPointerCapture(e.pointerId); pttDown(e); });
  ptt.addEventListener('pointerup', pttUp);
  ptt.addEventListener('pointercancel', pttUp);
  ptt.addEventListener('contextmenu', (e) => e.preventDefault());
  document.addEventListener('keydown', (e) => {
    if (e.code !== 'Space' || e.repeat || !ws || AUTO) return;
    const t = e.target;
    if (t !== ptt && t.closest && t.closest('button, select, input, textarea, a, [contenteditable]')) return;
    pttDown(e);
  });
  document.addEventListener('keyup', (e) => { if (e.code === 'Space' && !AUTO) pttUp(e); });
  window.addEventListener('blur', () => pttUp());

  function ask(text) {
    if (!text || !ws || ws.readyState !== 1) return false;
    touch();
    send({ type: 'text', text });
    return true;
  }
  SUGGESTIONS.forEach((s) => {
    const b = document.createElement('button');
    b.className = 'chip'; b.textContent = s;
    b.onclick = (e) => { ask(s); if (e.detail) b.blur(); };
    $('chips').appendChild(b);
  });
  function setMic(on) {
    micOn = on;
    $('micBtn').textContent = on ? 'Wycisz mikrofon' : 'Włącz mikrofon';
    send({ type: 'mic', on });
  }
  $('micBtn').onclick = (e) => { setMic(!micOn); if (e.detail) e.currentTarget.blur(); };
  $('startBtn').onclick = () => { retries = 0; start().catch(fail); };
  $('endBtn').onclick = end;
  $('stopTalkBtn').onclick = (e) => { send({ type: 'interrupt' }); if (e.detail) e.currentTarget.blur(); };
  $('saveBtn').onclick = () => {
    if (!transcript.length) return;
    const txt = transcript.map(([w, t]) => `${w}: ${t}`).join('\n\n');
    const a = document.createElement('a');
    const url = URL.createObjectURL(new Blob([txt], { type: 'text/plain;charset=utf-8' }));
    a.href = url;
    a.download = SAVE_FILENAME;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  };
  $('textForm').onsubmit = (e) => { e.preventDefault(); if (ask($('textInput').value.trim())) $('textInput').value = ''; };
  // "Napisz": a text field under the video wherever the side panel (with its own text field) is hidden:
  // kiosk mode, portrait and narrow screens.
  function panelVisible() { return $('textInput').offsetParent !== null; }
  function syncTypeBtn() {
    const show = document.body.classList.contains('started') && !panelVisible();
    $('typeBtn').hidden = !show;
    if (!show) setTyping(false);
  }
  function setTyping(on) {
    $('stageForm').hidden = !on;
    $('typeBtn').setAttribute('aria-expanded', String(on));
    if (on) $('stageInput').focus({ preventScroll: true });
  }
  $('typeBtn').onclick = () => { touch(); setTyping($('stageForm').hidden); };
  $('stageForm').onsubmit = (e) => {
    e.preventDefault();
    if (ask($('stageInput').value.trim())) $('stageInput').value = '';
  };
  $('stageInput').addEventListener('input', touch);
  window.addEventListener('resize', syncTypeBtn);
  new MutationObserver(syncTypeBtn).observe(document.body, { attributes: true, attributeFilter: ['class'] });
  $('textInput').addEventListener('input', touch);
  document.addEventListener('pointerdown', touch, true);
  document.addEventListener('keydown', touch, true);
  $('idleKeep').onclick = () => { touch(); $('pttBtn').focus({ preventScroll: true }); };
  if (AUTO) $('startHow').textContent = 'Potem mów śmiało, słucham bez przycisku.';
  window.addEventListener('pagehide', end);
  setMic(true);
})();
