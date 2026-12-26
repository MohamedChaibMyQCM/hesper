//! A report to send when asking for help. It must stay free of anything
//! private: no device names, no addresses, no account, no dates.

use crate::Shared;
use hesper_device::Service;
use std::fmt::Write;

fn service(s: Service) -> &'static str {
    match s {
        Service::Running => "running",
        Service::Stopped => "stopped",
        Service::NotInstalled => "not installed",
    }
}

pub fn write(shared: &Shared) -> String {
    let pc = shared.pc().clone();
    let advice = shared.advice();
    #[cfg(windows)]
    let power = shared.power().clone();
    let brain = shared.brain();
    let mut out = format!("Hesper {} report\n", env!("CARGO_PKG_VERSION"));
    let mut add = |name: &str, value: String| {
        let _ = writeln!(out, "{name}: {value}");
    };
    if let Some(pc) = &pc {
        add("Windows build", pc.windows_build.to_string());
        add("Processor", pc.processor.clone());
        add("Memory", format!("{} GB", pc.memory_gb));
        for g in &pc.graphics {
            let screen = if g.drives_screen { ", draws the screen" } else { "" };
            let codecs = if g.encodes.is_empty() {
                "nothing".into()
            } else {
                g.encodes.join(", ")
            };
            add("Graphics", format!("{}, encodes {codecs}{screen}", g.name));
        }
        for s in &pc.screens {
            let what = if s.is_virtual { ", virtual" } else { "" };
            add("Screen", format!("{} x {}, {} Hz{what}", s.width, s.height, s.hz));
        }
        if pc.screens.is_empty() {
            add("Screen", "none on".into());
        }
        add(
            "Virtual screen installed",
            if pc.virtual_screen { "yes" } else { "no" }.into(),
        );
        let sleep = pc.sleep_minutes.map_or("not known".into(), |m| match m {
            0 => "never".into(),
            m => format!("after {m} minutes"),
        });
        add("Sleep while plugged in", sleep);
        add("On battery", if pc.on_battery { "yes" } else { "no" }.into());
        add("Engine service", service(pc.engine).into());
        add("Tailscale service", service(pc.private_network).into());
    }
    #[cfg(windows)]
    {
        let word = |known: Option<bool>| known.map_or("not known", |yes| if yes { "yes" } else { "no" });
        add("Connects before sign-in", word(power.before_sign_in).into());
        add("Can wake itself", word(power.may_wake_itself).into());
        add("Network cards that can wake it", power.cards.len().to_string());
    }
    add("Hesper engine", brain.engine().unwrap_or("not connected").into());
    if let Some(count) = brain.devices().paired_count() {
        add("Paired devices", count.to_string());
    }
    let network = brain.network();
    let online = network.devices.iter().filter(|d| d.online).count();
    add(
        "Private network",
        format!(
            "{:?}, {} other devices, {online} online",
            network.status,
            network.devices.len()
        ),
    );
    let s = brain.settings();
    add(
        "Settings",
        format!(
            "adapt {}, frames {}, limit {} kbps, keep awake {}, at set times {}, clipboard {}",
            s.adaptive, s.adapt_frames, s.limit_kbps, s.keep_awake, s.awake_hours, s.share_clipboard
        ),
    );
    for s in brain.streams() {
        add(
            "Streaming now",
            format!(
                "{} x {} at {} fps, {}, {} of {} kbps, {:.1}% lost, {} ms, {:?}, bitrate can change: {}",
                s.width,
                s.height,
                s.fps,
                s.codec,
                s.live.target_kbps,
                s.max_kbps,
                s.live.loss * 100.0,
                s.live.rtt_ms,
                s.path,
                s.adjustable
            ),
        );
    }
    for s in brain.store().sessions(5).unwrap_or_default() {
        add(
            "Earlier session",
            format!(
                "{} s, {} x {} at {} fps, {}, {} kbps ({} to {}), {:.1}% lost, {} ms, {:?}",
                s.seconds,
                s.width,
                s.height,
                s.fps,
                s.codec,
                s.average_kbps,
                s.lowest_kbps,
                s.highest_kbps,
                s.loss * 100.0,
                s.average_rtt_ms,
                s.path
            ),
        );
    }
    for a in advice {
        add("Advice", a.what);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use hesper_network::{Device, Network, Path, Status};

    #[test]
    fn nothing_private_is_in_it() {
        let shared = Shared::new(hesper_config::Store::in_memory().unwrap());
        shared.brain().set_network(Network {
            status: Status::Ready,
            address: "100.64.0.1".parse().ok(),
            devices: vec![Device {
                name: "marias-phone".into(),
                system: "android".into(),
                online: true,
                addresses: vec!["100.64.0.2".parse().unwrap()],
                path: Path::Relay,
                relay: Some("mad".into()),
            }],
        });
        for message in [
            r#"{"type":"waiting","devices":[{"id":"a1","name":"marias-phone","address":"100.64.0.2"}]}"#,
            r#"{"type":"paired","devices":[{"id":"b2","name":"marias-phone"}]}"#,
        ] {
            shared.brain().on_message(serde_json::from_str(message).unwrap(), 0);
        }
        #[cfg(windows)]
        {
            *shared.pc() = Some(hesper_device::Pc::look());
        }
        let text = write(&shared);
        assert!(text.contains("Ready, 1 other devices, 1 online"), "{text}");
        assert!(text.contains("Paired devices: 1"), "{text}");
        let mut private = vec!["marias-phone".to_owned(), "100.64.".into(), "mad\n".into()];
        for name in ["USERNAME", "COMPUTERNAME", "USERPROFILE"] {
            private.extend(std::env::var(name).ok().filter(|v| v.len() > 3));
        }
        for p in private {
            assert!(!text.to_lowercase().contains(&p.to_lowercase()), "{p} in:\n{text}");
        }
    }
}
