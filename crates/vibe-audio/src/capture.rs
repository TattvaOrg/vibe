use std::io::Cursor;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::{Context, Result};
use pipewire as pw;
use pw::spa::param::audio::{AudioFormat, AudioInfoRaw};
use pw::spa::param::ParamType;
use pw::spa::pod::serialize::PodSerializer;
use pw::spa::pod::{Object, Pod, Value};
use pw::spa::utils::{Direction, SpaTypes};
use vibe_core::types::AudioState;

use crate::analysis::AudioAnalyzer;

struct StreamUserData {
    analyzer: AudioAnalyzer,
    accumulator: Vec<f32>,
    callback: Arc<dyn Fn(AudioState) + Send + Sync>,
    channels: usize,
}

/// Background audio capturer monitoring PipeWire desktop audio sink streams.
pub struct AudioCapture {
    running: Arc<AtomicBool>,
    thread_handle: Option<JoinHandle<()>>,
}

impl AudioCapture {
    /// Start PipeWire sink-monitor audio capture in a background thread.
    pub fn start<F>(on_audio_state: F) -> Result<Self>
    where
        F: Fn(AudioState) + Send + Sync + 'static,
    {
        let running = Arc::new(AtomicBool::new(true));
        let running_clone = running.clone();

        let thread_handle = thread::Builder::new()
            .name("vibe-pipewire-audio".into())
            .spawn(move || {
                pw::init();
                let callback = Arc::new(on_audio_state);
                while running_clone.load(Ordering::Relaxed) {
                    if let Err(e) = Self::run_pipewire_loop(&running_clone, callback.clone()) {
                        log::warn!("PipeWire audio monitor error, retrying in 2s: {:#}", e);
                        callback(AudioState::default());
                        thread::sleep(Duration::from_secs(2));
                    }
                }
            })
            .context("Spawning PipeWire audio capture thread")?;

        Ok(Self {
            running,
            thread_handle: Some(thread_handle),
        })
    }

    fn run_pipewire_loop(
        running: &Arc<AtomicBool>,
        callback: Arc<dyn Fn(AudioState) + Send + Sync>,
    ) -> Result<()> {
        let mainloop = pw::main_loop::MainLoopRc::new(None)
            .map_err(|e| anyhow::anyhow!("Failed to create PipeWire MainLoop: {:?}", e))?;
        let context = pw::context::ContextBox::new(&mainloop.loop_(), None)
            .map_err(|e| anyhow::anyhow!("Failed to create PipeWire Context: {:?}", e))?;
        let core = context
            .connect(None)
            .map_err(|e| anyhow::anyhow!("Failed to connect to PipeWire daemon: {:?}", e))?;

        let props = pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Audio",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Music",
            *pw::keys::STREAM_CAPTURE_SINK => "true",
        };

        let stream = pw::stream::StreamBox::new(&core, "vibe-audio-monitor", props)
            .map_err(|e| anyhow::anyhow!("Failed to create PipeWire Stream: {:?}", e))?;

        let user_data = StreamUserData {
            analyzer: AudioAnalyzer::new(2048, 48000.0),
            accumulator: Vec::with_capacity(4096),
            callback: callback.clone(),
            channels: 2,
        };

        let _listener = stream
            .add_local_listener_with_user_data(user_data)
            .state_changed(|_, _, old, new| {
                log::debug!("PipeWire stream state: {:?} -> {:?}", old, new);
            })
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

                let valid_len = chunk_size.min(slice.len());
                let sample_bytes = &slice[..valid_len];
                let float_count = sample_bytes.len() / std::mem::size_of::<f32>();
                if float_count == 0 {
                    return;
                }

                // Convert raw F32LE bytes to mono f32 samples
                let channels = data.channels.max(1);
                let mut floats = Vec::with_capacity(float_count);
                for chunk in sample_bytes.chunks_exact(4) {
                    floats.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                }

                if channels > 1 {
                    for frame in floats.chunks(channels) {
                        let sum: f32 = frame.iter().sum();
                        data.accumulator.push(sum / frame.len() as f32);
                    }
                } else {
                    data.accumulator.extend_from_slice(&floats);
                }

                while data.accumulator.len() >= 2048 {
                    let state = data.analyzer.process(&data.accumulator[..2048]);
                    (data.callback)(state);
                    data.accumulator.drain(..1024);
                }
            })
            .register()
            .map_err(|e| anyhow::anyhow!("Failed to register PipeWire stream listener: {:?}", e))?;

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
            .map_err(|e| anyhow::anyhow!("Failed to serialize SPA audio format Pod: {:?}", e))?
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
            .map_err(|e| anyhow::anyhow!("Failed to connect PipeWire monitor stream: {:?}", e))?;

        log::info!("PipeWire sink-monitor audio stream connected (stream.capture.sink = true)");

        // Periodic timer to allow clean shutdown when AudioCapture is dropped
        let mainloop_weak = mainloop.downgrade();
        let running_timer = running.clone();
        let _timer = mainloop.loop_().add_timer(move |_| {
            if !running_timer.load(Ordering::Relaxed) {
                if let Some(ml) = mainloop_weak.upgrade() {
                    ml.quit();
                }
            }
        });
        _timer
            .update_timer(
                Some(Duration::from_millis(200)),
                Some(Duration::from_millis(200)),
            )
            .into_result()
            .map_err(|e| anyhow::anyhow!("Failed to arm PipeWire shutdown timer: {:?}", e))?;

        mainloop.run();
        Ok(())
    }
}

impl Drop for AudioCapture {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
    }
}
