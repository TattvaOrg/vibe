use std::io::Cursor;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use pipewire as pw;
use pw::spa::param::audio::{AudioFormat, AudioInfoRaw};
use pw::spa::param::ParamType;
use pw::spa::pod::serialize::PodSerializer;
use pw::spa::pod::{Object, Pod, Value};
use pw::spa::utils::{Direction, SpaTypes};
use rustfft::{num_complex::Complex, Fft, FftPlanner};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioBeatPayload {
    pub bass: f32,
    pub active: bool,
}

pub struct BassAnalyzer {
    fft_size: usize,
    sample_rate: f32,
    fft: Arc<dyn Fft<f32>>,
    smoothed_bass: f32,
}

impl BassAnalyzer {
    pub fn new(fft_size: usize, sample_rate: f32) -> Self {
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(fft_size);
        Self {
            fft_size,
            sample_rate,
            fft,
            smoothed_bass: 0.0,
        }
    }

    /// Isolate low-end bass frequencies (20Hz-150Hz) and apply fast-attack, smooth-decay envelope.
    pub fn process(&mut self, samples: &[f32]) -> f32 {
        if samples.is_empty() {
            return self.decay_to_zero();
        }

        let len = samples.len().min(self.fft_size);
        let mut buffer = Vec::with_capacity(self.fft_size);
        for (i, &s) in samples.iter().take(len).enumerate() {
            let hann = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / len as f32).cos());
            buffer.push(Complex::new(s * hann, 0.0));
        }
        while buffer.len() < self.fft_size {
            buffer.push(Complex::new(0.0, 0.0));
        }

        self.fft.process(&mut buffer);

        let num_bins = self.fft_size / 2;
        let bin_width = self.sample_rate / self.fft_size as f32;
        let mut bass_sum = 0.0f32;
        let mut bass_count = 0usize;

        for (idx, c) in buffer.iter().take(num_bins).enumerate() {
            let freq = idx as f32 * bin_width;
            if (20.0..=150.0).contains(&freq) {
                bass_sum += (c.norm_sqr() / self.fft_size as f32).sqrt();
                bass_count += 1;
            }
        }

        let target = if bass_count > 0 {
            ((bass_sum / bass_count as f32) * 4.5).min(1.0)
        } else {
            0.0
        };

        let coeff = if target > self.smoothed_bass { 0.45 } else { 0.08 };
        self.smoothed_bass += (target - self.smoothed_bass) * coeff;
        if self.smoothed_bass < 0.002 {
            self.smoothed_bass = 0.0;
        }
        self.smoothed_bass
    }

    pub fn decay_to_zero(&mut self) -> f32 {
        self.smoothed_bass *= 0.85;
        if self.smoothed_bass < 0.002 {
            self.smoothed_bass = 0.0;
        }
        self.smoothed_bass
    }
}

struct StreamData {
    analyzer: BassAnalyzer,
    accumulator: Vec<f32>,
    channels: usize,
    last_process_ms: Arc<AtomicU64>,
    last_emit: Instant,
    was_active: bool,
    app: AppHandle,
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn spawn_audio_monitor(app: AppHandle, running: Arc<AtomicBool>) {
    thread::Builder::new()
        .name("lumn-pipewire".into())
        .spawn(move || {
            pw::init();
            while running.load(Ordering::Relaxed) {
                if let Err(e) = run_pipewire_loop(&app, &running) {
                    log::warn!("PipeWire sink monitor error, retrying in 2s: {e:#}");
                    let _ = app.emit(
                        "audio-beat",
                        AudioBeatPayload {
                            bass: 0.0,
                            active: false,
                        },
                    );
                    thread::sleep(Duration::from_secs(2));
                }
            }
        })
        .expect("spawning PipeWire audio thread");
}

fn run_pipewire_loop(app: &AppHandle, running: &Arc<AtomicBool>) -> Result<()> {
    let mainloop = pw::main_loop::MainLoopRc::new(None)
        .map_err(|e| anyhow::anyhow!("PipeWire MainLoop error: {e:?}"))?;
    let context = pw::context::ContextBox::new(&mainloop.loop_(), None)
        .map_err(|e| anyhow::anyhow!("PipeWire Context error: {e:?}"))?;
    let core = context
        .connect(None)
        .map_err(|e| anyhow::anyhow!("PipeWire connect error: {e:?}"))?;

    let props = pw::properties::properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_CATEGORY => "Capture",
        *pw::keys::MEDIA_ROLE => "Music",
        *pw::keys::APP_NAME => "Lumn",
        *pw::keys::NODE_NAME => "lumn-audio-monitor",
        *pw::keys::STREAM_CAPTURE_SINK => "true",
    };

    let stream = pw::stream::StreamBox::new(&core, "lumn-audio-monitor", props)
        .map_err(|e| anyhow::anyhow!("PipeWire Stream error: {e:?}"))?;

    let last_process_ms = Arc::new(AtomicU64::new(now_millis()));
    let user_data = StreamData {
        analyzer: BassAnalyzer::new(2048, 48000.0),
        accumulator: Vec::with_capacity(4096),
        channels: 2,
        last_process_ms: last_process_ms.clone(),
        last_emit: Instant::now(),
        was_active: false,
        app: app.clone(),
    };

    let _listener = stream
        .add_local_listener_with_user_data(user_data)
        .process(|stream, data| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let datas = buffer.datas_mut();
            let Some(d) = datas.first_mut() else {
                return;
            };
            let chunk_size = d.chunk().size() as usize;
            let Some(slice) = d.data() else {
                return;
            };

            let valid = chunk_size.min(slice.len());
            let bytes = &slice[..valid];
            if bytes.len() < 4 {
                return;
            }
            data.last_process_ms.store(now_millis(), Ordering::Relaxed);

            let channels = data.channels.max(1);
            let mut floats = Vec::with_capacity(bytes.len() / 4);
            for c in bytes.chunks_exact(4) {
                floats.push(f32::from_le_bytes([c[0], c[1], c[2], c[3]]));
            }

            if channels > 1 {
                for frame in floats.chunks(channels) {
                    data.accumulator
                        .push(frame.iter().sum::<f32>() / frame.len() as f32);
                }
            } else {
                data.accumulator.extend_from_slice(&floats);
            }

            while data.accumulator.len() >= 2048 {
                let bass = data.analyzer.process(&data.accumulator[..2048]);
                data.accumulator.drain(..1024);

                let active = bass > 0.002;
                // Throttle to ~60 FPS and stop emitting once silent
                if (active || data.was_active)
                    && data.last_emit.elapsed() >= Duration::from_millis(16)
                {
                    let _ = data.app.emit("audio-beat", AudioBeatPayload { bass, active });
                    data.last_emit = Instant::now();
                    data.was_active = active;
                }
            }
        })
        .register()
        .map_err(|e| anyhow::anyhow!("PipeWire listener error: {e:?}"))?;

    let mut audio_info = AudioInfoRaw::new();
    audio_info.set_format(AudioFormat::F32LE);
    audio_info.set_rate(48000);
    audio_info.set_channels(2);

    let obj = Object {
        type_: SpaTypes::ObjectParamFormat.as_raw(),
        id: ParamType::EnumFormat.as_raw(),
        properties: audio_info.into(),
    };
    let serialized = PodSerializer::serialize(Cursor::new(Vec::new()), &Value::Object(obj))
        .map_err(|e| anyhow::anyhow!("SPA Pod serialize error: {e:?}"))?
        .0
        .into_inner();
    let pod = Pod::from_bytes(&serialized).context("Invalid SPA Pod bytes")?;
    let mut params = [pod];

    stream
        .connect(
            Direction::Input,
            None,
            pw::stream::StreamFlags::AUTOCONNECT
                | pw::stream::StreamFlags::MAP_BUFFERS
                | pw::stream::StreamFlags::RT_PROCESS,
            &mut params,
        )
        .map_err(|e| anyhow::anyhow!("PipeWire stream connect error: {e:?}"))?;

    let ml_weak = mainloop.downgrade();
    let running_timer = running.clone();
    let app_timer = app.clone();
    let silent_emitted = Arc::new(AtomicBool::new(true));
    let _timer = mainloop.loop_().add_timer(move |_| {
        if !running_timer.load(Ordering::Relaxed) {
            if let Some(ml) = ml_weak.upgrade() {
                ml.quit();
            }
            return;
        }
        let elapsed = now_millis().saturating_sub(last_process_ms.load(Ordering::Relaxed));
        if elapsed > 150 && !silent_emitted.swap(true, Ordering::Relaxed) {
            let _ = app_timer.emit(
                "audio-beat",
                AudioBeatPayload {
                    bass: 0.0,
                    active: false,
                },
            );
        } else if elapsed <= 150 {
            silent_emitted.store(false, Ordering::Relaxed);
        }
    });
    _timer
        .update_timer(
            Some(Duration::from_millis(100)),
            Some(Duration::from_millis(100)),
        )
        .into_result()
        .map_err(|e| anyhow::anyhow!("PipeWire timer error: {e:?}"))?;

    mainloop.run();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolates_bass_and_decays_to_zero() {
        let mut analyzer = BassAnalyzer::new(2048, 48000.0);
        let tone: Vec<f32> = (0..2048)
            .map(|i| (2.0 * std::f32::consts::PI * 60.0 * i as f32 / 48000.0).sin() * 0.6)
            .collect();
        let active = analyzer.process(&tone);
        assert!(active > 0.05);

        let silence = vec![0.0f32; 2048];
        let mut decayed = active;
        for _ in 0..80 {
            decayed = analyzer.process(&silence);
        }
        assert_eq!(decayed, 0.0);
    }
}
