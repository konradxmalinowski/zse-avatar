// ZSE avatar client: WebRTC (avatar video + voice) + WebSocket (microphone up, events down).
// URL options: ?tryb=auto (hands-free VAD instead of push-to-talk), ?kiosk=1 (no side panel),
//              ?embed=1 (no top bar), ?server=https://host:8010, ?stun=stun:host:3478, ?badge=tekst
(() => {
  const $ = (id) => document.getElementById(id);
  const q = new URLSearchParams(location.search);
  if (q.get('embed') === '1') document.body.classList.add('embed');
  if (q.get('kiosk') === '1') document.body.classList.add('kiosk');
  if (q.get('badge')) $('badge').textContent = q.get('badge');
  const BASE = q.get('server') || '';
  const STUN = q.get('stun');
  const AUTO = q.get('tryb') === 'auto';
  const IDLE_RESET_MS = (+q.get('reset') || 120) * 1000;

  const STATE_LABEL = {
    idle: 'Kuba · wirtualny ambasador', listening: AUTO ? 'Słucham…' : 'Kuba · czekam na pytanie',
    hearing: 'Słyszę Cię…', transcribing: 'Rozpoznaję…', thinking: 'Myślę…', speaking: 'Mówię…', connecting: 'Łączę…',
  };
  const SUGGESTIONS = ['Jakie kierunki mogę wybrać?', 'Kim był Stanisław Staszic?', 'Jak się zapisać do szkoły?',
                       'Czym zajmuje się technik robotyk?', 'Czy są wyjazdy za granicę?', 'Kiedy jest Dzień Patrona?'];

  let pc = null, ws = null, ctx = null, micStream = null, node = null, micReady = null, micSrc = null;
  let micOn = true, held = false, botBubble = null, lastActivity = Date.now(), state = 'idle', idleTimer = null;
  let holdPeak = 0;
  const MIC_KEY = 'zse-mic';
  const store = { get(k) { try { return localStorage.getItem(k); } catch (e) { return null; } },
                  set(k, v) { try { localStorage.setItem(k, v); } catch (e) {} } };
  const transcript = [];

  // ---------------------------------------------------------------- UI helpers
  function setState(s) {
    state = s;
    $('nametag').dataset.s = s;
    $('statusText').textContent = STATE_LABEL[s] || s;
    $('stopTalkBtn').hidden = !(s === 'speaking' || s === 'thinking');
    if (s !== 'listening' && s !== 'idle') touch();
  }
  function touch() { lastActivity = Date.now(); }
  function addMsg(kind, text) {
    const el = document.createElement('div');
    el.className = 'msg ' + kind;
    el.textContent = text;
    $('log').appendChild(el);
    $('log').scrollTop = $('log').scrollHeight;
    return el;
  }
  function showSubs(question, answer) {
    $('subs').hidden = false;
    if (question !== undefined) $('subQ').textContent = question ? '„' + question + '”' : '';
    if (answer !== undefined) $('subA').textContent = answer;
  }
  function hint(text) {
    $('pttLabel').textContent = text;
    clearTimeout(hint.t);
    hint.t = setTimeout(resetPttLabel, 3500);
  }
  function resetPttLabel() {
    $('pttLabel').innerHTML = AUTO ? 'Mów śmiało – słucham' : 'Przytrzymaj i mów <kbd>spacja</kbd>';
  }
  function send(obj) { if (ws && ws.readyState === 1) ws.send(JSON.stringify(obj)); }

  // ---------------------------------------------------------------- server events
  function onEvent(ev) {
    switch (ev.type) {
      case 'state': setState(ev.state); break;
      case 'user':
        botBubble = null;
        addMsg('user', ev.text);
        transcript.push(['Ty', ev.text]);
        showSubs(ev.text, '');
        break;
      case 'avatar':          // sentence that is being spoken right now -> live subtitles
        if (ev.status === 'start' && ev.text) {
          if (!botBubble) { botBubble = addMsg('bot', ''); transcript.push(['Kuba', '']); }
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
      case 'not_heard': hint('Nie usłyszałem – przytrzymaj dłużej i mów wyraźnie'); break;
      case 'error': addMsg('sys', ev.text); break;
    }
  }

  // ---------------------------------------------------------------- connection
  async function waitIce(pc) {
    if (pc.iceGatheringState === 'complete') return;
    await new Promise((res) => {
      const t = setTimeout(res, 2000);
      pc.addEventListener('icegatheringstatechange', () => { if (pc.iceGatheringState === 'complete') { clearTimeout(t); res(); } });
    });
  }

  async function start() {
    $('startBtn').disabled = true;
    $('startBtn').textContent = 'Łączę…';
    touch();
    micReady = openMic(store.get(MIC_KEY))
      .then(async (s) => {
        micStream = s;
        try { await ensureLiveMic(); } catch (e) { console.warn('mic check', e); }
        return true;
      })
      .catch(() => { addMsg('sys', 'Brak dostępu do mikrofonu – możesz pisać pytania.'); return false; });

    pc = new RTCPeerConnection(STUN ? { iceServers: [{ urls: STUN }] } : {});
    pc.addTransceiver('video', { direction: 'recvonly' });
    pc.addTransceiver('audio', { direction: 'recvonly' });
    pc.addEventListener('track', (e) => {
      const v = $('video');
      if (v.srcObject !== e.streams[0]) v.srcObject = e.streams[0];
      v.play().catch(() => {});
    });
    $('video').addEventListener('playing', () => { $('video').hidden = false; }, { once: true });
    pc.addEventListener('connectionstatechange', () => {
      if (pc && ['failed', 'disconnected'].includes(pc.connectionState)) { addMsg('sys', 'Połączenie przerwane – uruchamiam ponownie.'); restart(); }
    });
    await pc.setLocalDescription(await pc.createOffer());
    await waitIce(pc);
    const r = await fetch(BASE + '/offer', {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ sdp: pc.localDescription.sdp, type: pc.localDescription.type }),
    });
    const answer = await r.json();
    if (!answer.sdp) throw new Error(answer.msg || 'serwer zajęty');
    await pc.setRemoteDescription(answer);

    ws = new WebSocket((BASE || location.origin).replace(/^http/, 'ws') + '/zse/ws?sessionid=' + encodeURIComponent(answer.sessionid));
    ws.binaryType = 'arraybuffer';
    ws.onmessage = (m) => onEvent(JSON.parse(m.data));
    ws.onclose = () => { if (pc) { addMsg('sys', 'Połączenie z serwerem zakończone.'); } };
    ws.onopen = async () => {
      send({ type: 'mode', mode: AUTO ? 'auto' : 'ptt' });
      send({ type: 'mic', on: false });
      send({ type: 'greet' });
      if (await micReady && ws && ws.readyState === 1) {
        await startMic();
        send({ type: 'mic', on: true });
        $('micBtn').hidden = !AUTO;
      } else {
        $('pttWrap').hidden = true;
      }
    };

    $('startOverlay').hidden = true;
    document.body.classList.add('started');
    $('controls').hidden = false;
    $('chips').hidden = false;
    $('textInput').disabled = $('sendBtn').disabled = false;
    resetPttLabel();
    idleTimer = setInterval(checkIdle, 5000);
  }

  async function startMic() {
    ctx = new AudioContext();
    await ctx.audioWorklet.addModule('mic-worklet.js');
    node = new AudioWorkletNode(ctx, 'mic-processor');
    node.port.onmessage = (e) => {
      if (e.data instanceof ArrayBuffer) {
        if (micOn && ws && ws.readyState === 1) ws.send(e.data);
      } else if (e.data && typeof e.data.level === 'number') {
        const l = e.data.level;
        $('meterBar').style.width = Math.min(100, Math.sqrt(l) * 300) + '%';
        if (held) holdPeak = Math.max(holdPeak, l);
      }
    };
    connectMic();
  }
  function connectMic() {
    try { micSrc && micSrc.disconnect(); } catch (e) {}
    micSrc = ctx.createMediaStreamSource(micStream);
    micSrc.connect(node);
  }

  // ---------------------------------------------------------------- microphone choice
  // A virtual microphone (phone apps like AudioRelay / Iriun) that is not connected delivers *digital silence*
  // (exactly 0). Then the avatar "hears nothing" – detect it, switch to a microphone that works, or tell the user.
  function openMic(deviceId) {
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
    if (await peakOf(micStream) > SILENT) { hideMicWarn(); await fillMicList(); return; }
    const current = micStream.getAudioTracks()[0].getSettings().deviceId;
    const devs = (await navigator.mediaDevices.enumerateDevices())
      .filter((d) => d.kind === 'audioinput' && d.deviceId !== current && !['default', 'communications'].includes(d.deviceId));
    for (const d of devs) {
      let s = null;
      try { s = await openMic(d.deviceId); } catch (e) { continue; }
      if (await peakOf(s) > SILENT) {
        addMsg('sys', `„${micLabel(micStream)}” nie daje dźwięku – przełączam na „${micLabel(s)}”.`);
        micStream.getTracks().forEach((t) => t.stop());
        micStream = s; store.set(MIC_KEY, d.deviceId);
        hideMicWarn(); await fillMicList(); return;
      }
      s.getTracks().forEach((t) => t.stop());
    }
    await fillMicList();
    showMicWarn(`Mikrofon „${micLabel(micStream)}” nie przesyła dźwięku. Podłącz mikrofon (albo uruchom aplikację ` +
                `mikrofonu w telefonie) i wybierz go z listy obok przycisku – możesz też klikać gotowe pytania.`);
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
    else showMicWarn(`„${micLabel(s)}” też nie przesyła dźwięku – sprawdź, czy jest podłączony i włączony.`);
  }
  function showMicWarn(text) { $('micWarn').textContent = text; $('micWarn').hidden = false; $('micPick').classList.add('alert'); }
  function hideMicWarn() { $('micWarn').hidden = true; $('micPick').classList.remove('alert'); }
  $('micSelect').onchange = (e) => switchMic(e.target.value);

  function end() {
    clearInterval(idleTimer);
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
    transcript.length = 0;
    botBubble = null; micOn = true; held = false;
    setState('idle');
  }
  function restart() { end(); setTimeout(() => start().catch(fail), 500); }
  function fail(e) { addMsg('sys', 'Nie udało się połączyć: ' + e.message); end(); }

  // kiosk: return to the start screen after inactivity so the next visitor starts fresh
  function checkIdle() {
    if (state === 'listening' || state === 'idle') {
      if (Date.now() - lastActivity > IDLE_RESET_MS) end();
    }
  }

  // ---------------------------------------------------------------- push-to-talk
  function pttDown(e) {
    if (e) e.preventDefault();
    if (held || !ws || !micStream) return;
    held = true; touch(); holdPeak = 0;
    $('pttBtn').classList.add('held');
    $('pttLabel').textContent = 'Mów… puść, gdy skończysz';
    showSubs('', '');
    send({ type: 'ptt_down' });
  }
  function pttUp(e) {
    if (e) e.preventDefault();
    if (!held) return;
    held = false;
    $('pttBtn').classList.remove('held');
    resetPttLabel();
    setTimeout(() => {
      send({ type: 'ptt_up' });   // 250 ms later: keep the last syllable
      if (holdPeak < 0.0005) {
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
    if (e.code === 'Space' && !e.repeat && document.activeElement !== $('textInput') && ws && !AUTO) pttDown(e);
  });
  document.addEventListener('keyup', (e) => { if (e.code === 'Space' && !AUTO) pttUp(e); });

  // ---------------------------------------------------------------- other controls
  function ask(text) {
    if (!text || !ws || ws.readyState !== 1) return;
    touch();
    send({ type: 'text', text });
  }
  SUGGESTIONS.forEach((s) => {
    const b = document.createElement('button');
    b.className = 'chip'; b.textContent = s;
    b.onclick = () => ask(s);
    $('chips').appendChild(b);
  });
  function setMic(on) {
    micOn = on;
    $('micBtn').textContent = on ? 'Wycisz mikrofon' : 'Włącz mikrofon';
    send({ type: 'mic', on });
  }
  $('micBtn').onclick = () => setMic(!micOn);
  $('startBtn').onclick = () => start().catch(fail);
  $('endBtn').onclick = end;
  $('stopTalkBtn').onclick = () => send({ type: 'interrupt' });
  $('saveBtn').onclick = () => {
    const txt = transcript.map(([w, t]) => `${w}: ${t}`).join('\n\n');
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([txt], { type: 'text/plain;charset=utf-8' }));
    a.download = 'rozmowa-z-kuba-zse.txt';
    a.click();
  };
  $('textForm').onsubmit = (e) => { e.preventDefault(); ask($('textInput').value.trim()); $('textInput').value = ''; };
  window.addEventListener('pagehide', end);
  setMic(true);
})();
