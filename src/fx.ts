// Zero-dependency tactile haptics + subtle Web Audio synth cues for Virgo.
let audioCtx: AudioContext | null = null;

function playTone(freq: number, durationMs: number, type: OscillatorType = "triangle", gain = 0.06) {
  try {
    const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!Ctx) return;
    if (!audioCtx) audioCtx = new Ctx();
    const osc = audioCtx.createOscillator();
    const g = audioCtx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, audioCtx.currentTime);
    g.gain.setValueAtTime(gain, audioCtx.currentTime);
    g.gain.exponentialRampToValueAtTime(0.001, audioCtx.currentTime + durationMs / 1000);
    osc.connect(g);
    g.connect(audioCtx.destination);
    osc.start();
    osc.stop(audioCtx.currentTime + durationMs / 1000);
  } catch {
    // Ignore autoplay or unsupported audio errors
  }
}

export const fx = {
  crit() {
    navigator.vibrate?.([35, 30, 60]);
    playTone(523.25, 140, "triangle", 0.08);
    setTimeout(() => playTone(659.25, 160, "triangle", 0.08), 80);
    setTimeout(() => playTone(783.99, 260, "triangle", 0.09), 160);
  },
  success() {
    navigator.vibrate?.(25);
    playTone(440, 120, "sine", 0.05);
    setTimeout(() => playTone(554.37, 160, "sine", 0.05), 70);
  },
  partial() {
    navigator.vibrate?.([20, 20, 20]);
    playTone(392, 140, "triangle", 0.05);
  },
  fail() {
    navigator.vibrate?.(45);
    playTone(220, 180, "sawtooth", 0.04);
    setTimeout(() => playTone(164.81, 220, "sawtooth", 0.04), 90);
  },
  pin() {
    navigator.vibrate?.(15);
    playTone(660, 70, "sine", 0.04);
  },
};
