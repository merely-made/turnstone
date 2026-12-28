use super::*;

const BASE: [f32; 4] = [0.038, 0.061, 0.094, 1.];
const TAB: [f32; 4] = [0.104, 0.178, 0.24, 1.];
const PRIMARY: [f32; 4] = [0.044, 0.354, 0.33, 1.];

// Offsets are bytes in the original text. A page starts and ends only on
// UTF-8 boundaries, including when its width changes partway through Read.
fn line(text: &str, cells: usize) -> (&str, usize) {
    let mut width = 0;
    for (index, c) in text.char_indices() {
        if c == '\n' {
            return (&text[..index], index + 1);
        }
        width += match c {
            '\t' => 8,
            c if c.is_ascii() => 1,
            _ => 2,
        };
        if width > cells && index > 0 {
            return (&text[..index], index);
        }
    }
    (text, text.len())
}

impl Selection {
    fn visual(&self, scene: &mut netrender::Scene, w: f32, available: f32) -> f32 {
        let top = 80.;
        let width = (w - 48.).max(1.);
        match &self.visual {
            Some(Visual::Image(key, pixels)) => {
                let fit = (width / pixels.width as f32)
                    .min(available.max(1.) / pixels.height as f32)
                    .min(1.);
                let x = (w - pixels.width as f32 * fit) * 0.5;
                scene.push_image(
                    x,
                    top,
                    w - x,
                    top + pixels.height as f32 * fit,
                    *key,
                    pixels.clone(),
                );
                top + pixels.height as f32 * fit + 8.
            },
            Some(Visual::Interval { left, right }) => {
                scene.push_rect(24., top, w - 24., top + 21., TAB);
                scene.push_rect(
                    24. + left * width,
                    top,
                    24. + right * width,
                    top + 21.,
                    [0.31, 0.9, 0.71, 1.],
                );
                top + 32.
            },
            None => top,
        }
    }
}

impl View {
    pub(in crate::document_parts) fn draw_selection(
        &mut self,
        scene: &mut netrender::Scene,
        width: u32,
        height: u32,
    ) -> bool {
        let Some(reader) = self.selection_reader.as_mut() else {
            return false;
        };
        let (w, h) = (width as f32, height as f32);
        *scene = netrender::Scene::new(width, height);
        scene.push_rect(0., 0., w, h, BASE);
        let labels = self.labels.as_mut().expect("selection labels");
        labels.add(
            scene,
            BoardRect::new(10., 6., (w - 20.).max(1.), 28.),
            "Read selection",
            PRIMARY,
        );
        labels.add(
            scene,
            BoardRect::new(10., 38., (w - 20.).max(1.), 28.),
            &reader.heading,
            TAB,
        );
        let mut y = reader.visual(scene, w, h - 172.);
        let columns = (((w - 56.) / 13.).floor().max(1.) as usize).min(160);
        let mut offset = reader.start;
        while y + 21. < h - 44. && offset < reader.contents.len() {
            let (row, len) = line(&reader.contents[offset..], columns);
            labels.add(
                scene,
                BoardRect::new(16., y, (w - 32.).max(1.), 21.),
                row,
                BASE,
            );
            offset += len;
            y += 21.;
        }
        reader.next = offset;
        let can_back = !reader.previous.is_empty();
        let can_next = reader.next < reader.contents.len();
        let y = (h - 37.).max(0.);
        let mut x = 10.;
        let count = 1 + usize::from(can_back) + usize::from(can_next);
        let span = ((w - 20.) / count as f32).clamp(1., 135.);
        for (visible, cmd) in [(true, BACK), (can_back, PRIOR), (can_next, NEXT)] {
            if visible {
                let rect = BoardRect::new(x, y, (span - 4.).max(1.), 30.);
                labels.add(scene, rect, cmd, if cmd == BACK { PRIMARY } else { TAB });
                self.buttons.push((rect, Hit::Command(reader.member, cmd)));
                x += span;
            }
        }
        let index = reader.previous.len() + 1;
        if x + 120. < w {
            labels.add(
                scene,
                BoardRect::new(x + 8., y, w - x - 16., 30.),
                &format!("Page {index} · Esc to return"),
                BASE,
            );
        }
        self.status = format!(
            "Read selection · {} · page {index}\n{}",
            reader.heading,
            &reader.contents[reader.start..reader.next]
        );
        if let Err(message) = labels.finish(scene, width, height) {
            self.status = message;
        }
        true
    }
}

#[test]
fn narrow_text_paging_covers_each_byte_including_line_breaks() {
    let s = "αβ\n\nC 🐉 D\n";
    for n in [1, 2, 8, 18] {
        let mut pos = 0;
        while pos < s.len() {
            let (_, taken) = line(&s[pos..], n);
            assert!(taken > 0);
            pos += taken;
        }
        assert_eq!(pos, s.len());
    }
}
