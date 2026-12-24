//! Opt-in measurement only. No user data: this command requires a loopback
//! test invite and one explicitly supplied silent fixture.
use crate::{
    gui,
    gui::Gui,
    local_backend::LocalRoomBackend,
    protocol::Invite,
    room::{RoomBackend, RoomCommandError, RoomRole},
    source::Source,
    Syncer,
};
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::Path,
    sync::OnceLock,
    time::{Duration, Instant},
};
#[link(name = "kernel32")]
extern "system" {
    fn QueryPerformanceCounter(value: *mut i64) -> i32;
    fn QueryPerformanceFrequency(value: *mut i64) -> i32;
}
extern "C" {
    fn media_rate_value() -> f64;
    fn gui_test_frame_probe(begin: *mut u64, end: *mut u64, method: *mut i32) -> i32;
}
pub(crate) fn clock_ms() -> u64 {
    static FREQ: OnceLock<i64> = OnceLock::new();
    let freq = *FREQ.get_or_init(|| {
        let mut x = 0;
        unsafe { QueryPerformanceFrequency(&mut x) };
        assert!(x > 0);
        x
    });
    let mut q = 0;
    unsafe { QueryPerformanceCounter(&mut q) };
    assert!(q >= 0);
    ((q as i128 * 1000) / (freq as i128)) as u64
}
fn err(e: impl ToString) -> String {
    e.to_string()
}
const COMMANDS: [(u64, &str, bool); 4] = [
    (0, "play", true),
    (5500, "seek", true),
    (17500, "pause", false),
    (20000, "resume", true),
];
const TITLE: &str = "SyncBench exact chat fixture";
fn val<T: ToString>(v: Option<T>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}
pub(crate) fn session(
    mode: &str,
    invfile: &Path,
    file: &Path,
    folder: &Path,
    scenario: &str,
) -> Result<(), String> {
    let host = mode == "host";
    if !host && mode != "guest" {
        return Err("bench role".into());
    }
    if !matches!(scenario, "direct" | "delay-drop" | "http-range") {
        return Err("bench scenario".into());
    }
    let text = fs::read_to_string(invfile).map_err(err)?;
    let inv = Invite::parse(
        text.lines()
            .nth(if host { 0 } else { 1 })
            .ok_or("bench invite")?,
    )?;
    if !inv.addr.ip().is_loopback() {
        return Err("bench requires loopback invite".into());
    }
    let path = Source::parse(file.as_os_str())?;
    let id = path.id()?;
    let fast_frames = std::env::var_os("RAVE_SYNC_BENCH_FAST_FRAMES").is_some();
    let frame_mode = fast_frames || std::env::var_os("RAVE_SYNC_BENCH_FRAMES").is_some();
    if frame_mode && scenario != "direct" {
        return Err("frame check only supports direct fixture".into());
    }
    let g = Gui::new(!frame_mode)?;
    if frame_mode {
        gui::resize(730, 520);
    }
    g.screen(3);
    path.open(true)?;
    let init = Instant::now();
    while !gui::ready() || gui::dur() == 0 {
        g.pump();
        gui::check()?;
        if init.elapsed() > Duration::from_secs(12) {
            return Err("bench media init timeout".into());
        }
        g.wait(20);
    }
    if !(29000..=31000).contains(&gui::dur()) {
        return Err("bench fixture must be 30s".into());
    }
    gui::fit();
    let c = LocalRoomBackend::join_typed(
        inv,
        if host {
            "Bench host".into()
        } else {
            "Bench guest".into()
        },
        id,
        gui::dur(),
    );
    let mut sync = Syncer::new();
    let mut samples =
        BufWriter::new(File::create(folder.join(format!("{mode}-raw.csv"))).map_err(err)?);
    let mut events =
        BufWriter::new(File::create(folder.join(format!("{mode}-events.csv"))).map_err(err)?);
    writeln!(samples,"t_ms,generation,revision,target_ms,player_ms,room_play,player_play,seeking,rtt_ms,rate_actual,rate_tracked,seek_age_ms,snapshot_age_ms,connected,frames").map_err(err)?;
    writeln!(events, "event,t_ms,revision,requested_ms,play").map_err(err)?;
    let mut frame_log = if frame_mode && !fast_frames {
        let mut f =
            BufWriter::new(File::create(folder.join(format!("{mode}-frames.csv"))).map_err(err)?);
        writeln!(f, "file,start_ms,end_ms,view_w,view_h,fit_w,fit_h").map_err(err)?;
        Some(f)
    } else {
        None
    };
    let mut fast_log = if fast_frames {
        let mut f = BufWriter::new(
            File::create(folder.join(format!("{mode}-fast-frames.csv"))).map_err(err)?,
        );
        writeln!(f, "start_ms,end_ms,frame_id,method").map_err(err)?;
        Some(f)
    } else {
        None
    };
    let mut fast_slow_or_invalid = 0usize;
    let mut frame_count = 0usize;
    let mut next_frame = 0u64;
    let control = folder.join("anchor.txt");
    let started = Instant::now();
    let mut anchor = None;
    let mut stage = 0usize;
    let mut disconnect = false;
    let mut chat_sent = false;
    let mut ack = false;
    let mut chat_seen = false;
    let mut seen = 0u8;
    let mut original_id = None;
    let mut latest_gen = 0;
    let mut frames = 0i64;
    let mut next_sample = 0u64;
    let mut next_sync = 0u64;
    let mut last_rev = None;
    loop {
        g.pump();
        gui::check()?;
        let mut now = clock_ms();
        let v = c.view();
        if now >= next_sync {
            sync.adjust(v.snapshot.as_deref(), v.generation)?;
            next_sync = clock_ms() + 40;
        }
        now = clock_ms();
        frames = frames.max(gui::frames());
        latest_gen = latest_gen.max(v.generation);
        if let Some(id) = v.id {
            if original_id.is_some_and(|old| old != id) {
                return Err("bench ID changed".into());
            }
            original_id = Some(id);
        }
        if let Some(role) = v.role {
            if (role == RoomRole::Host) != host {
                return Err("bench role changed".into());
            }
        }
        if let Some(s) = &v.snapshot {
            if let Some((gen, rev)) = last_rev {
                if v.generation < gen || (v.generation == gen && s.rev < rev) {
                    return Err("bench revision regression".into());
                }
            }
            last_rev = Some((v.generation, s.rev));
            if s.rev <= 4 {
                seen |= 1 << s.rev;
            }
            let chat_count = s.chat.iter().filter(|x| x.text == TITLE).count();
            if chat_count > 1 {
                return Err("bench duplicated exact chat".into());
            }
            if chat_count == 1 {
                chat_seen = true;
            }
            if s.members.len() == 2 && v.role.is_some() {
                if host && anchor.is_none() {
                    let t = now + 1000;
                    fs::write(&control, t.to_string()).map_err(err)?;
                    anchor = Some(t);
                }
                if !host && !chat_sent {
                    if c.set_playback(s.pos, !s.play) != Err(RoomCommandError::NotHost) {
                        return Err("bench guest controls accepted".into());
                    }
                    if !c.send_chat(TITLE.into()) {
                        return Err("bench chat queue failed".into());
                    }
                    chat_sent = true;
                }
            }
        }
        if !host && chat_sent && chat_seen && v.pending_chat == 0 {
            ack = true;
        }
        if anchor.is_none() && !host {
            if let Ok(t) = fs::read_to_string(&control) {
                anchor = t.trim().parse::<u64>().ok();
            }
        }
        if let Some(t) = anchor {
            if host && stage < COMMANDS.len() && now >= t + COMMANDS[stage].0 {
                let (offset, kind, play) = COMMANDS[stage];
                let s = v.snapshot.as_ref().ok_or("bench host lost snapshot")?;
                if s.rev != stage as u64 {
                    return Err(format!(
                        "bench host expected revision {stage}, got {}",
                        s.rev
                    ));
                }
                let pos = match kind {
                    "play" => 0,
                    "seek" => 4000,
                    _ => gui::pos(),
                };
                let command_t = clock_ms();
                if command_t > t + offset + 300 {
                    return Err("bench host schedule lag".into());
                }
                c.set_playback(pos, play).map_err(err)?;
                writeln!(
                    events,
                    "{kind},{command_t},{},{},{}",
                    stage + 1,
                    pos,
                    u8::from(play)
                )
                .map_err(err)?;
                events.flush().map_err(err)?;
                stage += 1;
            } else if !host && scenario != "delay-drop" && !disconnect && now >= t + 12000 {
                let event_time = clock_ms();
                c.reconnect_for_test()?;
                writeln!(events, "reconnect,{event_time},2,,").map_err(err)?;
                events.flush().map_err(err)?;
                disconnect = true;
            }
            if now >= t + if host { 29000 } else { 28000 } {
                if seen != 0b11111
                    || !chat_seen
                    || frames <= 0
                    || original_id.is_none()
                    || (host && stage != COMMANDS.len())
                    || (!host && (!ack || latest_gen < 2))
                {
                    return Err(format!("bench acceptance {mode}: states={seen:05b} chat={chat_seen} ack={ack} frames={frames} gen={latest_gen}"));
                }
                samples.flush().map_err(err)?;
                events.flush().map_err(err)?;
                if let Some(log) = &mut frame_log {
                    log.flush().map_err(err)?;
                }
                if let Some(log) = &mut fast_log {
                    log.flush().map_err(err)?;
                }
                println!("PASS benchmark {mode}: revisions={seen:05b}, exact chat, frames_counter={frames}, generation={latest_gen}, ack={ack}");
                return Ok(());
            }
        }
        // Separate visual trial only: no desktop capture and no app/user content.
        // Save exact own-window pixels and capture timing; never infer IDs from clocks.
        if let (Some(t), Some(log)) = (anchor, &mut frame_log) {
            let age = now.saturating_sub(t);
            if ((2800..5000).contains(&age) || (23000..27000).contains(&age))
                && now >= next_frame
                && frame_count < 32
            {
                let file = format!("{mode}-frame-{frame_count:03}.png");
                let begin = clock_ms();
                let captured = g.capture(&folder.join(&file)).is_ok();
                let end = clock_ms();
                if captured {
                    writeln!(
                        log,
                        "{file},{begin},{end},{},{},{},{}",
                        gui::video_metric(0),
                        gui::video_metric(1),
                        gui::video_metric(2),
                        gui::video_metric(3)
                    )
                    .map_err(err)?;
                }
                frame_count += 1;
                next_frame = t + ((end.saturating_sub(t) / 300) + 1) * 300;
                now = clock_ms();
            }
        }
        if let (Some(t), Some(log)) = (anchor, &mut fast_log) {
            let age = now.saturating_sub(t);
            let window = (2800..5000).contains(&age)
                || (8200..11500).contains(&age)
                || (15200..17000).contains(&age)
                || (22600..27500).contains(&age);
            if window
                && now >= next_frame
                && frame_count < 220
                && !(frame_count >= 12 && fast_slow_or_invalid >= 10)
            {
                let mut begin = 0u64;
                let mut end = 0u64;
                let mut method = 0i32;
                let id = unsafe { gui_test_frame_probe(&mut begin, &mut end, &mut method) };
                if id < 0 || end.saturating_sub(begin) > 35 {
                    fast_slow_or_invalid += 1;
                }
                writeln!(log, "{begin},{end},{id},{method}").map_err(err)?;
                frame_count += 1;
                now = clock_ms();
                next_frame = t + ((now.saturating_sub(t) / 60) + 1) * 60;
            }
        }
        if now >= next_sample {
            let stamp = clock_ms();
            let s = v
                .snapshot
                .as_ref()
                .filter(|s| s.received.elapsed() <= Duration::from_secs(2));
            let rate = unsafe { media_rate_value() };
            writeln!(
                samples,
                "{stamp},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                v.generation,
                val(s.map(|s| s.rev)),
                val(s.map(|s| s.target())),
                gui::pos(),
                val(s.map(|s| u8::from(s.play))),
                u8::from(gui::playing()),
                u8::from(gui::seeking()),
                val(s.map(|s| s.rtt)),
                val((rate.is_finite() && rate > 0.).then_some(format!("{rate:.5}"))),
                sync.rate,
                sync.fix.elapsed().as_millis(),
                val(s.map(|s| s.received.elapsed().as_millis())),
                u8::from(c.is_connected()),
                frames
            )
            .map_err(err)?;
            next_sample = stamp + 50;
        }
        if started.elapsed() > Duration::from_secs(46) {
            return Err("bench timeout".into());
        }
        g.wait(10);
    }
}
