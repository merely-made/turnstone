//! A platform decoder may spend time on preroll. Keep it off the UI thread.
//! Admission, generation and every target are checked again before retaining.
use super::*;
use std::sync::mpsc::{TryRecvError, sync_channel};

impl Shell {
    pub(super) fn cut_videos(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        mut captures: Vec<Capture>,
        videos: Vec<(usize, Target, Vec<u8>, u32)>,
        credit: Option<String>,
    ) -> Result<(), String> {
        if self.part_work.cutting {
            return Err("A video selection is still being prepared".into());
        }
        let claim = self.part_claim()?;
        let runtime = self
            .app
            .graph_runtimes
            .get(graph)
            .ok_or("Missing Map")?
            .instance;
        let (tx, rx) = sync_channel(1);
        let wake = self.fetch_wake.clone();
        let budget = crate::retained_clip::limits()?.max_bytes;
        std::thread::Builder::new()
            .name("turnstone-video-selection".to_string())
            .spawn(move || {
                let result = (|| {
                    for (i, target, held, track) in videos {
                        let clip = Capture::video(target, &held, track, budget)
                            .map_err(|e| format!("Selection {}: {e}", i + 1))?;
                        captures.insert(i, clip);
                    }
                    Ok::<_, String>(captures)
                })();
                let _ = tx.send(result);
                wake();
            })
            .map_err(|e| e.to_string())?;
        self.part_work.cutting = true;
        self.part_status(
            pane,
            "Cutting the selected video track · other tracks excluded",
        );
        self.part_work.tasks.push(Box::new(move |s| {
            let result = match rx.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => Err("Video worker stopped".into()),
                Ok(v) => v,
            };
            s.part_work.cutting = false;
            if !claim.valid(s)
                || s.app.graph_for_pane(pane) != Some(graph)
                || s.app.graph_runtimes.get(graph).map(|r| r.instance) != Some(runtime)
            {
                s.part_status(pane, "Selection retired · Map or owner changed");
                return true;
            }
            if let Err(e) = result.and_then(|clips| {
                for c in &clips {
                    s.copy_source_for(pane, &c.target)?;
                }
                s.capture_parts(pane, graph, clips, credit.clone(), vec![])
            }) {
                s.part_status(pane, e);
            }
            true
        }));
        Ok(())
    }
}
