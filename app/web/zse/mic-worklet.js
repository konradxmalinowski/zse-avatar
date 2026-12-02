// AudioWorklet: downsample microphone audio to 16 kHz mono int16 and post ~40 ms frames.
class MicProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.ratio = sampleRate / 16000;
    this.pos = 0;
    this.buf = new Int16Array(640);
    this.n = 0;
    this.ticks = 0;
  }
  process(inputs) {
    const ch = inputs[0] && inputs[0][0];
    if (!ch) return true;
    let sumSq = 0;
    // simple linear-interpolation resampler (good enough for speech, VAD and Whisper)
    while (this.pos < ch.length) {
      const i = Math.floor(this.pos), f = this.pos - i;
      const s = i + 1 < ch.length ? ch[i] * (1 - f) + ch[i + 1] * f : ch[i];
      const v = Math.max(-1, Math.min(1, s));
      sumSq += v * v;
      this.buf[this.n++] = v * 32767;
      if (this.n === this.buf.length) {
        this.port.postMessage(this.buf.buffer, [this.buf.buffer]);
        this.buf = new Int16Array(640);
        this.n = 0;
      }
      this.pos += this.ratio;
    }
    this.pos -= ch.length;
    this.levelAcc = (this.levelAcc || 0) + sumSq;
    this.levelN = (this.levelN || 0) + ch.length / this.ratio;
    if (++this.ticks % 12 === 0) {  // ~30 level updates per second
      this.port.postMessage({ level: Math.sqrt(this.levelAcc / Math.max(1, this.levelN)) });
      this.levelAcc = 0; this.levelN = 0;
    }
    return true;
  }
}
registerProcessor('mic-processor', MicProcessor);
