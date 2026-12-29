use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Deserialize)]
struct Video {
    file: String,
    colors: [String; 3],
    accent: String,
    slides: Vec<[String; 2]>,
}

fn ffmpeg(dir: &Path) -> Command {
    let mut command = Command::new("ffmpeg");
    command.current_dir(dir).args(["-y", "-v", "error"]);
    command
}
fn checked(command: &mut Command) -> Result<()> {
    let output = command
        .output()
        .context("No se pudo ejecutar ffmpeg o ffprobe")?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

fn generate(video: Video, media: &Path, probe: bool) -> Result<()> {
    let work = tempfile::tempdir()?;
    let dir = work.path();
    for font in ["seguisb.ttf", "segoeui.ttf"] {
        fs::copy(Path::new("C:/Windows/Fonts").join(font), dir.join(font))?;
    }
    let [a, b, c] = &video.colors;
    let gradient = format!(
        "gradients=s=1280x720:r=24:d=19:c0={a}:c1={b}:c2={c}:nb_colors=3:x0=0:y0=0:x1=1280:y1=720"
    );
    let mut concat = String::new();
    for (i, [title, subtitle]) in video
        .slides
        .iter()
        .take(if probe { 1 } else { usize::MAX })
        .enumerate()
    {
        let (size, y, sub_y) = if i == 0 {
            (64, 240, 360)
        } else {
            (46, 250, 340)
        };
        fs::write(dir.join("title.txt"), title)?;
        fs::write(dir.join("subtitle.txt"), subtitle)?;
        let filter = format!(
            "[0:v]drawbox=x='(t*180)-1280*floor((t*180)/1280)':y=612:w=120:h=40:color={}@0.8:t=fill,\
            drawtext=fontfile=seguisb.ttf:textfile=title.txt:fontsize={size}:fontcolor=white:x='(w-text_w)/2':y={y}:box=1:boxcolor=black@0.4:boxborderw=16,\
            drawtext=fontfile=segoeui.ttf:textfile=subtitle.txt:fontsize=32:fontcolor=0xf5eeda:x='(w-text_w)/2':y={sub_y}:box=1:boxcolor=black@0.35:boxborderw=12,\
            noise=alls=36:allf=t,format=yuv420p[v]",
            video.accent
        );
        let segment = format!("seg{i:02}.mp4");
        checked(ffmpeg(dir).args([
            "-f",
            "lavfi",
            "-i",
            &gradient,
            "-filter_complex",
            &filter,
            "-map",
            "[v]",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-b:v",
            "2500k",
            "-maxrate",
            "2500k",
            "-bufsize",
            "5000k",
            "-r",
            "24",
            "-movflags",
            "+faststart",
            &segment,
        ]))?;
        println!(
            "{} segmento {i}: {} bytes",
            video.file,
            fs::metadata(dir.join(&segment))?.len()
        );
        concat.push_str(&format!("file '{segment}'\n"));
    }
    if probe {
        return Ok(());
    }
    fs::write(dir.join("list.txt"), concat)?;
    let staging = tempfile::Builder::new()
        .suffix(".mp4")
        .tempfile_in(media)?
        .into_temp_path();
    checked(
        ffmpeg(dir)
            .args([
                "-f",
                "concat",
                "-i",
                "list.txt",
                "-c",
                "copy",
                "-movflags",
                "+faststart",
            ])
            .arg(&staging),
    )?;
    checked(
        Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration,size",
                "-of",
                "json",
            ])
            .arg(&staging),
    )?;
    staging.persist(media.join(video.file))?;
    Ok(())
}

fn main() -> Result<()> {
    let probe = std::env::args().skip(1).any(|s| s == "--probe");
    let media: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/ia-desde-cero/media");
    if !probe {
        fs::create_dir_all(&media)?
    }
    let videos: Vec<Video> = serde_json::from_str(include_str!("videos.json"))?;
    for video in videos.into_iter().take(if probe { 1 } else { usize::MAX }) {
        generate(video, &media, probe)?;
    }
    Ok(())
}
