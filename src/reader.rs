use lector_interactivo::Book;
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};
use uuid::Uuid;

const PRELOAD_RADIUS: usize = 2;

pub struct Reader {
    pub book: Arc<Book>,
    pub origin: String,
    pub index: usize,
    heights: Vec<i64>,
    loaded: Vec<bool>,
    viewport: i64,
    estimated_height: i64,
    page_start: i64,
    book_height: i64,
    offset: f64,
    from_bottom: bool,
    end: bool,
    saved: Option<usize>,
    warning: Option<Value>,
    pub failed: bool,
}
impl Reader {
    pub fn new(book: Arc<Book>, index: usize, viewport: i64) -> Self {
        let n = book.manifest.pages.len();
        Self {
            book,
            index,
            origin: format!("https://{}.localhost", Uuid::new_v4()),
            heights: vec![0; n],
            loaded: vec![false; n],
            viewport,
            estimated_height: viewport,
            page_start: index as i64 * viewport,
            book_height: n as i64 * viewport,
            offset: 0.,
            from_bottom: false,
            end: false,
            saved: None,
            warning: None,
            failed: false,
        }
    }
    pub fn page(&self) -> &lector_interactivo::Page {
        &self.book.manifest.pages[self.index]
    }
    pub fn state(&self) -> Value {
        let id = &self.page().id;
        let ready = self.loaded[self.index] && !self.failed;
        json!({"status":if self.failed{"error"}else if ready{"ready"}else{"loading"},
            "currentPageId":ready.then_some(id),"targetPageId":id,"book":self.book.manifest,"warning":self.warning,
            "error":self.failed.then(||json!({"message":"No se pudo cargar la página"}))})
    }
    pub fn save(&mut self, dir: &Path) {
        if self.book.preview.is_some()
            || self.saved == Some(self.index)
            || !self.loaded[self.index]
            || self.failed
        {
            return;
        }
        self.saved = Some(self.index);
        self.warning = self
            .book
            .manifest
            .save(dir, &self.page().id)
            .err()
            .map(|_| json!({"message":"No se pudo guardar el progreso de lectura"}));
    }
    fn height(&self, i: usize) -> i64 {
        match self.heights[i] {
            0 => self.estimated_height,
            height => height.max(self.viewport),
        }
    }
    fn update_range(&mut self) {
        // Las páginas descargadas conservan su última medida aunque salgan de la precarga.
        let mut total = 0;
        let mut count = 0;
        for &height in &self.heights {
            if height > 0 {
                total += height.max(self.viewport);
                count += 1;
            }
        }
        self.estimated_height = total.checked_div(count).unwrap_or(self.viewport);
        self.book_height = total + (self.heights.len() as i64 - count) * self.estimated_height;
        self.page_start = (0..self.index).map(|i| self.height(i)).sum();
    }
    fn select(&mut self, i: usize, offset: f64) {
        for j in self.neighbors() {
            if j.abs_diff(i) > PRELOAD_RADIUS {
                self.loaded[j] = false
            }
        }
        if i > self.index {
            self.page_start += (self.index..i).map(|p| self.height(p)).sum::<i64>();
        } else if i < self.index {
            self.page_start -= (i..self.index).map(|p| self.height(p)).sum::<i64>();
        }
        self.index = i;
        self.offset = offset.max(0.);
        self.from_bottom = false;
        self.end = false;
        self.failed = false;
    }
    fn neighbors(&self) -> std::ops::RangeInclusive<usize> {
        self.index.saturating_sub(PRELOAD_RADIUS)
            ..=(self.index + PRELOAD_RADIUS).min(self.heights.len() - 1)
    }
    fn wheel(&mut self, delta: f64) {
        let mut offset = self.offset + delta;
        let mut i = self.index;
        while offset < 0. && i > 0 {
            i -= 1;
            offset += self.height(i) as f64;
        }
        while offset >= self.height(i) as f64 && i + 1 < self.heights.len() {
            offset -= self.height(i) as f64;
            i += 1;
        }
        // Al retroceder, la página que ya se ve debe conservar su posición al llegar la medida.
        let from_bottom = i < self.index || (i == self.index && self.from_bottom);
        self.select(i, offset);
        self.from_bottom =
            from_bottom && (!self.loaded[i] || offset > (self.height(i) - self.viewport) as f64);
    }
    pub fn handle(&mut self, command: &str, v: &Value) -> bool {
        let old = (self.index, self.loaded[self.index], self.failed);
        let number = || v.as_f64().unwrap_or_default();
        match command {
            "goTo" => {
                if let Some(i) = v.as_str().and_then(|id| self.book.manifest.index(id)) {
                    if self.failed {
                        self.origin = format!("https://{}.localhost", Uuid::new_v4());
                        self.loaded.fill(false)
                    }
                    self.select(i, 0.);
                }
            }
            "resize" => {
                let viewport = (number() as i64).clamp(1, 100000);
                if viewport != self.viewport {
                    self.viewport = viewport;
                    self.update_range();
                }
            }
            "height" if v[0] == self.origin => {
                if let Some(i) = self
                    .neighbors()
                    .find(|&i| v[1] == self.book.manifest.pages[i].id)
                {
                    self.loaded[i] = true;
                    let before = self.height(i);
                    self.heights[i] = v[2].as_i64().unwrap_or_default().clamp(1, 1000000000);
                    self.update_range();
                    if i == self.index {
                        self.failed = false;
                        if self.end {
                            self.offset = (self.height(i) - self.viewport) as f64;
                            self.end = false
                        } else if self.from_bottom {
                            let delta = self.height(i) - before;
                            self.offset = (self.offset + delta as f64).max(0.);
                            self.from_bottom =
                                self.offset > (self.height(i) - self.viewport) as f64;
                        }
                    }
                }
            }
            "seek" => {
                let mut top = v[0].as_i64().unwrap_or_default().max(0);
                let end = v[1] == true;
                let mut i = 0;
                while i + 1 < self.heights.len() && (end || top >= self.height(i)) {
                    top -= self.height(i);
                    i += 1;
                }
                self.select(
                    i,
                    if end {
                        self.height(i) - self.viewport
                    } else {
                        top
                    } as f64,
                );
                self.end = end && !self.loaded[i];
            }
            "scroll"
                if v[0] == self.origin && v[1] == self.page().id && self.loaded[self.index] =>
            {
                let max = (self.height(self.index) - self.viewport) as f64;
                // Un aviso de la página puede llegar al estar ya entre dos páginas.
                if self.offset <= max
                    && let Some(top) = v[2].as_f64()
                {
                    self.offset = top.clamp(0., max);
                }
            }
            "wheel" if !self.failed => self.wheel(number()),
            "failed" if v[0] == self.origin && v[1] == self.page().id => self.failed = true,
            _ => {}
        }
        let max = self.height(self.index)
            - if self.index + 1 < self.heights.len() {
                1
            } else {
                self.viewport
            };
        self.offset = self.offset.min(max as f64);
        old != (self.index, self.loaded[self.index], self.failed)
    }
    pub fn layout(&self) -> Value {
        let h = self.viewport;
        let offset = self.offset.round() as i64;
        let max = self.height(self.index) - h;
        let shift = (offset - max).max(0);
        let items: Vec<_> = self
            .neighbors()
            .map(|i| {
                let p = &self.book.manifest.pages[i];
                let (y, scroll) = if i < self.index {
                    (-h, self.height(i) - h)
                } else if i == self.index {
                    (-shift, offset.min(max))
                } else {
                    ((i - self.index) as i64 * h - shift, 0)
                };
                json!({"id":p.id,"path":p.path,"y":y,"scroll":scroll})
            })
            .collect();
        json!({"origin":self.origin,"edit":self.book.preview.is_some(),"top":self.page_start+offset,"start":self.page_start,"viewport":h,"max":self.book_height-h,"items":items})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lector_interactivo::project::{self, Source};
    use std::fs;

    fn two_pages() -> anyhow::Result<Reader> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("fuente");
        fs::create_dir(&source)?;
        let source = project::create(&source, "Prueba")?;
        let manifest = source.join("book.json");
        let mut book: Value = serde_json::from_slice(&fs::read(&manifest)?)?;
        book["pages"].as_array_mut().unwrap().push(json!({
            "id": "segunda", "title": "Segunda", "path": "segunda.html"
        }));
        fs::write(manifest, book.to_string())?;
        fs::write(source.join("segunda.html"), "<h1>Segunda</h1>")?;
        let archive = temp.path().join("prueba.libi");
        Source::inspect(&source)?.pack(&archive)?;
        Ok(Reader::new(Arc::new(Book::open(&archive)?), 0, 100))
    }

    #[test]
    fn wheel_moves_before_neighbor_measurement() -> anyhow::Result<()> {
        let mut reader = two_pages()?;
        let origin = reader.origin.clone();
        reader.handle("height", &json!([origin, "inicio", 200]));
        reader.handle("wheel", &json!(120));
        assert_eq!(reader.layout()["top"], 120);
        assert_eq!(reader.layout()["items"][1]["y"], 80);
        reader.handle("wheel", &json!(30));
        assert_eq!(reader.layout()["top"], 150);
        reader.handle("height", &json!([origin, "segunda", 300]));
        assert_eq!(reader.layout()["top"], 150);
        reader.handle("height", &json!([origin, "segunda", 320]));
        assert_eq!(reader.layout()["top"], 150);

        let mut reader = Reader::new(reader.book, 1, 100);
        let origin = reader.origin.clone();
        reader.handle("height", &json!([origin, "segunda", 300]));
        reader.handle("wheel", &json!(-40));
        assert_eq!(reader.layout()["items"][1]["y"], 40);
        reader.handle("wheel", &json!(-10));
        assert_eq!(reader.layout()["items"][1]["y"], 50);
        reader.handle("height", &json!([origin, "inicio", 100]));
        assert_eq!(reader.layout()["items"][1]["y"], 50);
        reader.handle("height", &json!([origin, "inicio", 200]));
        assert_eq!(reader.layout()["items"][1]["y"], 50);
        assert_eq!(reader.layout()["top"], 150);
        assert_eq!(reader.index, 0);
        Ok(())
    }

    #[test]
    fn reversing_scroll_while_loading_keeps_position() -> anyhow::Result<()> {
        let mut reader = two_pages()?;
        let origin = reader.origin.clone();
        reader.handle("height", &json!([origin, "inicio", 200]));
        reader.handle("wheel", &json!(120));
        reader.handle("wheel", &json!(-15));
        reader.handle("height", &json!([origin, "segunda", 300]));
        assert_eq!(reader.layout()["top"], 105);
        Ok(())
    }

    #[test]
    fn seek_uses_estimated_length_for_unmeasured_pages() -> anyhow::Result<()> {
        let mut book = two_pages()?.book;
        let pages = &mut Arc::get_mut(&mut book).unwrap().manifest.pages;
        for n in 3..=120 {
            pages.push(lector_interactivo::Page {
                id: n.to_string(),
                title: n.to_string(),
                path: format!("{n}.html"),
            });
        }
        let mut reader = Reader::new(book, 0, 100);
        let origin = reader.origin.clone();
        reader.handle("height", &json!([origin, "inicio", 9000]));
        reader.handle("height", &json!([origin, "segunda", 11000]));
        let max = reader.layout()["max"].as_i64().unwrap();
        reader.handle("seek", &json!([max * 83 / 100, false]));
        assert_eq!(reader.index, 99);
        assert_eq!(max, 120 * 10000 - 100);
        reader.handle("height", &json!([origin, "100", 10000]));
        assert_eq!(reader.layout()["top"], max * 83 / 100);
        reader.handle("seek", &json!([max, true]));
        reader.handle("height", &json!([origin, "120", 12000]));
        assert_eq!(reader.index, 119);
        assert_eq!(reader.layout()["top"], reader.layout()["max"]);
        Ok(())
    }

    #[test]
    fn scroll_range_tracks_measurements_and_viewport() -> anyhow::Result<()> {
        let mut reader = two_pages()?;
        let origin = reader.origin.clone();
        reader.handle("height", &json!([origin, "inicio", 200]));
        reader.handle("height", &json!([origin, "segunda", 300]));
        assert_eq!(reader.layout()["max"], 400);
        reader.handle("scroll", &json!([origin, "inicio", 60]));
        assert_eq!(reader.layout()["top"], 60);
        reader.handle("scroll", &json!([origin, "segunda", 15]));
        assert_eq!(reader.layout()["top"], 60);
        reader.handle("wheel", &json!(60));
        reader.handle("scroll", &json!([origin, "inicio", 100]));
        assert_eq!(reader.layout()["top"], 120);
        reader.handle("wheel", &json!(110));
        assert_eq!(reader.index, 1);
        assert_eq!(reader.layout()["top"], 230);
        reader.handle("height", &json!([origin, "inicio", 80]));
        assert_eq!(reader.layout()["top"], 130);
        reader.handle("resize", &json!(120));
        assert_eq!(reader.layout()["top"], 150);
        assert_eq!(reader.layout()["max"], 300);
        reader.handle("wheel", &json!(-80));
        assert_eq!(reader.index, 0);
        assert_eq!(reader.layout()["top"], 70);
        Ok(())
    }
}
