//! Run alone, one test thread, in release. Report process RSS separately
//! from reference counts: a freed reading can stay in the allocator.
use super::*;
use chirograph::document::{Edition, Part};
use std::time::Instant;

#[cfg(windows)]
fn resident_kib() -> Option<u64> {
    use std::os::windows::process::CommandExt;
    let reply = std::process::Command::new("powershell.exe")
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("(Get-Process -Id {}).WorkingSet64", std::process::id()),
        ])
        .output()
        .ok()?;
    Some(
        std::str::from_utf8(&reply.stdout)
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()?
            / 1024,
    )
}
#[cfg(not(windows))]
fn resident_kib() -> Option<u64> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find(|l| l.starts_with("VmRSS:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}
fn make(n: usize, family: &str) -> Reading {
    let mut r = Reading::new(Edition::new("offline", "file:///parts", "1", family));
    r.push(None, Part::new("0", "collection", "Root"));
    for i in 1..n {
        let parent = if family == "deep" {
            (i - 1).to_string()
        } else {
            "0".into()
        };
        r.push(
            Some(&parent),
            Part::new(i.to_string(), "cell", format!("Cell {i}")),
        );
        if family == "repeated" && i > 1 {
            r.connect("0", "1", "includes");
        }
    }
    r
}
#[test]
#[ignore = "release scale table, one test thread"]
fn document_parts_windows() {
    for n in [10_000usize, 100_000] {
        for family in ["deep", "wide", "repeated"] {
            let before = resident_kib();
            let mut views = Views::default();
            let pane = PaneId(12);
            let member = Uuid::new_v4();
            let reading = make(n, family);
            let begin = Instant::now();
            let v = views.get(pane);
            v.install(member, reading).unwrap();
            let map = v.maps.get_mut(&member).unwrap();
            let mut root = cartography::document_map::Placement {
                root: "0".into(),
                path: vec![],
            };
            if family == "deep" {
                for i in 0..63 {
                    root.path.push(format!("e{i}"));
                    map.arrangement.expanded.insert(root.clone());
                }
            }
            let bounds = BoardRect::new(10., 0., 300., 2200.);
            map.project(bounds);
            let cold = begin.elapsed();
            let held = resident_kib();
            for window in [6, 32, 64] {
                let map = views.get(pane).maps.get_mut(&member).unwrap();
                map.page_size = window;
                map.offset = 0;
                map.project(bounds);
                let original = map.rows.iter().map(|r| r.place.clone()).collect::<Vec<_>>();
                assert_eq!(original.len(), window);
                if map.has_more {
                    map.page(true);
                    map.project(bounds);
                    map.page(false);
                    map.project(bounds);
                    assert!(map.rows.iter().map(|r| &r.place).eq(original.iter()));
                }
                let mut frames = (0..21)
                    .map(|_| {
                        let start = Instant::now();
                        map.project(bounds);
                        start.elapsed()
                    })
                    .collect::<Vec<_>>();
                frames.sort_unstable();
                let box_ = map.rows[1].rect;
                let at = (box_.x + 1., box_.y + 1.);
                let start = Instant::now();
                assert!(views.press(pane, at.0, at.1));
                assert!(views.cancel(pane));
                assert!(!views.release(pane, 440., 400.));
                let cancel = start.elapsed();
                let start = Instant::now();
                assert!(views.press(pane, at.0, at.1));
                assert!(views.release(pane, at.0, at.1));
                let input = start.elapsed();
                assert!(views.get(pane).current.is_some());
                views.get(pane).current = None;
                assert!(views.drain().is_empty());
                eprintln!(
                    "parts {family} available={n} projected={window} cold={cold:?} median={:?} input={input:?} cancel={cancel:?} retained=0 disclosed=0 served=0",
                    frames[10]
                );
                if n == 10000 && !cfg!(debug_assertions) {
                    assert!(frames[10].as_millis() < 8 && input.as_millis() < 16);
                }
            }
            let v = views.get(pane);
            let old = v.maps[&member].offer(&v.maps[&member].rows[1]);
            let now = Instant::now();
            v.command(member, "Close");
            let collapse = now.elapsed();
            assert!(v.maps.is_empty());
            assert!(v.ordered.is_empty());
            eprintln!(
                "parts {family} available={n} collapse={collapse:?} RSS_KiB before={before:?} held={held:?} closed={:?}",
                resident_kib()
            );
            v.install(member, make(n, family)).unwrap();
            let map = v.maps.get_mut(&member).unwrap();
            map.project(bounds);
            assert_eq!(old.target, map.rows[1].target);
            assert!(!map.current(&old));
        }
    }
}
