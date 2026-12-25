use std::path::Path;

use super::audio::AudioSource;
use super::encoder::Encoder;
use super::overlay;
use crate::replay::parts;

pub const PREVIEW_FPS: u32 = 15;
pub const TEST_SIZE: (u32, u32) = (640, 360);
pub const NULL_SINK: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

const AUDIO_FILTER: &str = "aresample=async=1:first_pts=0";
const PREVIEW_SCALE: &str = "scale=640:-2:flags=bilinear,format=yuvj420p";
const SEGMENT_SECONDS: u32 = 5;

pub enum VideoArgs<'a> {
    Pipe {
        path: &'a str,
        width: u32,
        height: u32,
    },
    Ddagrab {
        monitor_index: u32,
    },
}

pub struct ReplayArgs<'a> {
    pub folder: &'a Path,
    pub part: u32,
}

pub struct LiveArgs<'a> {
    pub video: VideoArgs<'a>,
    pub audio: &'a AudioSource,
    pub whip_url: &'a str,
    pub encoder: Encoder,
    pub fps: u32,
    pub kbps: u32,
    pub resolution: u32,
    pub replay: Option<ReplayArgs<'a>>,
    pub preview_pipe: Option<&'a str>,
}

#[derive(Default)]
struct Line(Vec<String>);

impl Line {
    fn words(&mut self, text: &str) {
        self.0.extend(text.split(' ').map(String::from));
    }

    fn pair(&mut self, name: &str, value: impl ToString) {
        self.0.extend([name.to_string(), value.to_string()]);
    }

    fn video(&mut self, video: &VideoArgs, fps: u32) {
        match video {
            VideoArgs::Pipe {
                path,
                width,
                height,
            } => {
                self.words(&format!(
                    "-f rawvideo -pix_fmt bgra -video_size {width}x{height}"
                ));
                self.words(&format!("-framerate {fps} -thread_queue_size 64"));
                self.pair("-i", path);
            }
            VideoArgs::Ddagrab { monitor_index } => self.words(&format!(
                "-f lavfi -i ddagrab=output_idx={monitor_index}:framerate={fps}"
            )),
        }
    }
}

fn filter(video: &VideoArgs, scale: &str) -> String {
    match video {
        VideoArgs::Pipe { .. } => scale.to_string(),
        VideoArgs::Ddagrab { .. } => format!("hwdownload,format=bgra,{scale}"),
    }
}

pub fn preview(video: &VideoArgs) -> Vec<String> {
    let mut line = Line::default();
    line.words("-hide_banner -loglevel error -nostats");
    line.video(video, PREVIEW_FPS);
    line.pair("-vf", filter(video, PREVIEW_SCALE));
    line.words(&format!("-q:v 7 -r {PREVIEW_FPS} -f mpjpeg pipe:1"));
    line.0
}

pub fn thumbnail(monitor_index: u32) -> Vec<String> {
    let mut line = Line::default();
    line.words("-hide_banner -loglevel error -f lavfi");
    line.words(&format!(
        "-i ddagrab=output_idx={monitor_index}:framerate=5 -frames:v 1"
    ));
    line.words("-vf hwdownload,format=bgra,scale=320:-2:flags=bilinear,format=yuvj420p");
    line.words("-q:v 8 -f mjpeg pipe:1");
    line.0
}

pub fn live(args: &LiveArgs) -> Vec<String> {
    let (encoder, fps, kbps) = (args.encoder, args.fps, args.kbps);
    let height = args.resolution.max(360);
    let width = (height * 16 / 9) & !1;
    let scale = filter(&args.video, &format!(
        "scale='min(iw,{width})':'min(ih,{height})':force_original_aspect_ratio=decrease:force_divisible_by=2:flags=bilinear,format=yuv420p"
    ));

    let mut line = Line::default();
    line.words("-hide_banner -y -loglevel verbose -nostats -progress pipe:1 -stats_period 0.25");
    line.video(&args.video, fps);
    match args.audio {
        AudioSource::Pipe {
            path,
            rate,
            channels,
        } => {
            line.words("-thread_queue_size 512 -f f32le");
            line.words(&format!("-ar {rate} -ac {channels}"));
            line.pair("-i", path);
        }
        AudioSource::Silent => line.words("-f lavfi -i anullsrc=r=48000:cl=stereo"),
    }

    if let Some(replay) = &args.replay {
        let burnt = match overlay::filter(replay.folder, args.resolution) {
            Some(texts) => format!("split=2[vw][vt];[vt]{texts}[vr]"),
            None => "split=2[vw][vr]".to_string(),
        };
        line.pair(
            "-filter_complex",
            format!("[0:v]{scale},{burnt};[1:a]{AUDIO_FILTER},asplit=2[aw][ar]"),
        );
        line.words("-map [vw] -map [aw]");
    } else {
        line.words("-map 0:v -map 1:a");
        line.pair("-vf", &scale);
        line.pair("-af", AUDIO_FILTER);
    }

    line.words(&live_encoder(encoder, fps, kbps));
    line.words("-c:a libopus -b:a 96k -ar 48000 -ac 2 -ts_buffer_size 4194304 -f whip");
    line.0.push(args.whip_url.to_string());

    if let Some(ReplayArgs { folder, part }) = &args.replay {
        line.words("-map [vr] -map [ar]");
        line.0.extend(replay_encoder(encoder, fps, kbps));
        line.0.extend(replay_audio());
        line.words(&format!(
            "-f segment -segment_time {SEGMENT_SECONDS} -segment_format mp4"
        ));
        line.words("-segment_format_options movflags=+frag_keyframe+empty_moov");
        line.words("-reset_timestamps 1");
        let list = folder.join(parts::list_name(*part));
        line.pair("-segment_list", list.display());
        line.words("-segment_list_type csv -segment_list_flags +live");
        let segments = folder.join(parts::segment_pattern(*part));
        line.0.push(segments.display().to_string());
    }

    if let Some(pipe) = args.preview_pipe {
        line.words("-map 0:v");
        line.pair("-vf", filter(&args.video, PREVIEW_SCALE));
        line.words("-r 2 -c:v mjpeg -q:v 7 -f mpjpeg");
        line.0.push(pipe.to_string());
    }
    line.0
}

fn live_encoder(encoder: Encoder, fps: u32, kbps: u32) -> String {
    let (speed, highest, end) = match encoder {
        Encoder::X264 => (
            "-preset veryfast -tune zerolatency -profile:v baseline",
            kbps * 5 / 4,
            "",
        ),
        Encoder::Nvenc => (
            "-preset p1 -tune ull -rc cbr -zerolatency 1 -delay 0 -profile:v baseline",
            kbps,
            "",
        ),
        Encoder::Amf => (
            "-usage lowlatency -quality speed -rc cbr -forced_idr 1 -profile:v main",
            kbps,
            " -force_key_frames expr:gte(t,n_forced*2)",
        ),
    };
    format!(
        "-c:v {} {speed} -bf 0 -g {} -r {fps} -b:v {kbps}k -maxrate {highest}k -bufsize {kbps}k{end}",
        encoder.name(),
        2 * fps
    )
}

pub fn replay_encoder(encoder: Encoder, fps: u32, kbps: u32) -> Vec<String> {
    let limits = format!("-maxrate {}k -bufsize {}k", kbps * 5 / 4, kbps * 2);
    let quality = match encoder {
        Encoder::X264 => "-preset veryfast".to_string(),
        Encoder::Nvenc => format!("-preset p5 -tune hq -rc vbr {limits}"),
        Encoder::Amf => format!("-usage transcoding -quality quality -rc vbr_peak {limits}"),
    };
    let mut line = Line::default();
    line.words(&format!(
        "-c:v {} {quality} -profile:v high -pix_fmt yuv420p -g {} -r {fps} -b:v {kbps}k",
        encoder.name(),
        2 * fps
    ));
    line.0
}

pub fn replay_audio() -> Vec<String> {
    let mut line = Line::default();
    line.words("-c:a aac -b:a 160k -ar 48000 -ac 2");
    line.0
}

pub fn encoder_test(encoder: Encoder) -> Vec<String> {
    let (name, (width, height)) = (encoder.name(), TEST_SIZE);
    let output = format!("-c:v {name} -b:v 1000k -f mp4 -movflags +frag_keyframe+empty_moov");
    let mut line = Line::default();
    line.words("-hide_banner -y -loglevel error -nostats -f rawvideo -pix_fmt bgra");
    line.words(&format!(
        "-video_size {width}x{height} -framerate 30 -i pipe:0"
    ));
    line.words("-filter_complex [0:v]format=yuv420p,split=2[a][b]");
    line.words(&format!(
        "-map [a] {output} pipe:1 -map [b] {output} {NULL_SINK}"
    ));
    line.0
}

pub fn rejected(tail: &[String]) -> Option<String> {
    let is_refusal = |line: &&String| line.contains("Error splitting the argument list");
    tail.iter().find(is_refusal).cloned()
}
