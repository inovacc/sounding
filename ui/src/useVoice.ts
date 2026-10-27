// Lumi's dictation: idle → recording (microphone, at most a minute) → transcribing → idle. The
// recording lives only in this window's memory until its transcription returns; the words go to
// the question box for the person to review, never sent on their own. A recording shorter than
// 600 ms or quieter than the silence threshold is dropped before anything leaves (from silence
// the model invents a sentence). Stopping while transcribing discards the answer when it arrives.
import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorText } from "./api";

const MAX_SECONDS = 60;
const MIN_MS = 600;
/** Peak RMS (of full scale) below which a recording is silence. */
const SILENCE_PEAK_RMS = 0.02;
const MIME = "audio/webm;codecs=opus";

export type VoiceStatus = "idle" | "recording" | "transcribing";

export function useVoice(onText: (text: string) => void) {
  const [status, setStatus] = useState<VoiceStatus>("idle");
  const [seconds, setSeconds] = useState(0);
  const [note, setNote] = useState<string | null>(null);
  const stream = useRef<MediaStream | null>(null);
  const recorder = useRef<MediaRecorder | null>(null);
  const chunks = useRef<Blob[]>([]);
  const context = useRef<AudioContext | null>(null);
  const peak = useRef(0);
  const sampling = useRef<number | null>(null);
  const timer = useRef<number | null>(null);
  const started = useRef(0);
  const discard = useRef(false);
  const generation = useRef(0);
  const level = useRef(0);

  const release = useCallback(() => {
    if (timer.current !== null) clearInterval(timer.current);
    if (sampling.current !== null) cancelAnimationFrame(sampling.current);
    timer.current = sampling.current = null;
    stream.current?.getTracks().forEach((t) => t.stop());
    stream.current = null;
    void context.current?.close().catch(() => undefined);
    context.current = null;
    recorder.current = null;
  }, []);

  useEffect(() => () => {
    discard.current = true;
    generation.current++;
    recorder.current?.state === "recording" && recorder.current.stop();
    release();
  }, [release]);

  const start = useCallback(async () => {
    setNote(null);
    discard.current = false;
    chunks.current = [];
    peak.current = 0;
    try {
      stream.current = await navigator.mediaDevices.getUserMedia({ audio: true });
    } catch (e) {
      setNote(`No se pudo usar el micrófono: ${e instanceof Error ? e.message : String(e)}`);
      return;
    }
    // The silence gate reads the live level; a webview without Web Audio fails open.
    let measured = false;
    try {
      context.current = new AudioContext();
      const analyser = context.current.createAnalyser();
      analyser.fftSize = 2048;
      context.current.createMediaStreamSource(stream.current).connect(analyser);
      const buf = new Float32Array(analyser.fftSize);
      const tick = () => {
        analyser.getFloatTimeDomainData(buf);
        let sum = 0;
        for (const v of buf) sum += v * v;
        const rms = Math.sqrt(sum / buf.length);
        level.current = rms;
        peak.current = Math.max(peak.current, rms);
        sampling.current = requestAnimationFrame(tick);
      };
      tick();
      measured = true;
    } catch {
      measured = false;
    }
    const rec = new MediaRecorder(stream.current, MediaRecorder.isTypeSupported(MIME) ? { mimeType: MIME } : undefined);
    recorder.current = rec;
    rec.ondataavailable = (e) => e.data.size > 0 && chunks.current.push(e.data);
    rec.onstop = async () => {
      const ms = performance.now() - started.current;
      const type = rec.mimeType || "audio/webm";
      const quiet = measured && peak.current < SILENCE_PEAK_RMS;
      release();
      if (discard.current) {
        setStatus("idle");
        return;
      }
      if (ms < MIN_MS || quiet) {
        setStatus("idle");
        setNote(quiet ? "No se oyó nada: no se envió la grabación." : "La grabación fue demasiado corta: no se envió.");
        return;
      }
      setStatus("transcribing");
      const mine = ++generation.current;
      try {
        const blob = new Blob(chunks.current, { type });
        chunks.current = [];
        const url = await new Promise<string>((ok, err) => {
          const r = new FileReader();
          r.onload = () => ok(String(r.result));
          r.onerror = () => err(r.error);
          r.readAsDataURL(blob);
        });
        const text = await api.lumiTranscribe(type, url.slice(url.indexOf(",") + 1));
        if (mine !== generation.current) return;
        if (text.trim()) onText(text.trim());
        else setNote("No se entendió ninguna palabra.");
      } catch (e) {
        if (mine === generation.current) setNote(errorText(e));
      } finally {
        if (mine === generation.current) setStatus("idle");
      }
    };
    started.current = performance.now();
    rec.start();
    setSeconds(0);
    setStatus("recording");
    timer.current = window.setInterval(() => {
      const s = Math.floor((performance.now() - started.current) / 1000);
      setSeconds(s);
      if (s >= MAX_SECONDS && rec.state === "recording") rec.stop();
    }, 250);
  }, [onText, release]);

  /** Ends the recording and transcribes it. */
  const stop = useCallback(() => {
    if (recorder.current?.state === "recording") recorder.current.stop();
  }, []);

  /** Ends the recording, or abandons the transcription, sending or keeping nothing. */
  const cancel = useCallback(() => {
    discard.current = true;
    generation.current++;
    if (recorder.current?.state === "recording") recorder.current.stop();
    else release();
    chunks.current = [];
    setStatus("idle");
  }, [release]);

  return { status, seconds, note, level, start, stop, cancel, maxSeconds: MAX_SECONDS };
}
