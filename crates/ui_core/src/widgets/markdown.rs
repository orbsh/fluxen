//! Streaming markdown state for a `text` node (ADR 0103).
//!
//! `brookmd-core` keeps one parser per text node and turns an appended chunk into a
//! `Patch`: committed blocks (stable IDs, final HTML) plus the active blocks still being
//! built. This wrapper keeps the committed/active lists and emits only the block updates a
//! view needs, so a streaming token never re-parses the whole document.

use brook_md_core::{Patch, StreamParser};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// One markdown source stream and its current blocks.
pub(crate) struct MarkdownDoc {
    parser: StreamParser,
    source: String,
    committed: Vec<(u64, Arc<str>)>,
    active: Vec<(u64, Arc<str>)>,
}

/// The block keys in document order, plus only the HTML entries that changed in this sync.
pub(crate) struct MarkdownDelta {
    pub keys: Vec<u64>,
    pub updates: Vec<(u64, Arc<str>)>,
}

impl MarkdownDoc {
    pub fn new() -> Self {
        Self {
            parser: Self::fresh_parser(),
            source: String::new(),
            committed: Vec::new(),
            active: Vec::new(),
        }
    }

    fn fresh_parser() -> StreamParser {
        // GFM parity with the previous `markdown` crate's `Options::gfm()` for the parts the
        // renderer actually showed: tables, task lists and strikethrough are always on in the
        // core; literals and footnotes are builder options.
        StreamParser::new()
            .with_gfm_autolinks(true)
            .with_gfm_footnotes(true)
    }

    /// Synchronize from the latest full slot value. Growth is fed as an append chunk; a
    /// replacement or shrink starts a fresh parser and re-feeds the whole value.
    pub fn sync(&mut self, now: &str) -> MarkdownDelta {
        let mut updates = Vec::new();
        if now == self.source {
            return self.delta(updates);
        }
        if now.len() > self.source.len() && now.starts_with(&self.source) {
            let chunk = now[self.source.len()..].to_owned();
            self.source = now.to_owned();
            let patch = self.parser.append(&chunk);
            self.apply(patch, &mut updates);
        } else if now.is_empty() {
            self.parser = Self::fresh_parser();
            self.source.clear();
            self.committed.clear();
            self.active.clear();
        } else {
            self.parser = Self::fresh_parser();
            self.source = now.to_owned();
            self.committed.clear();
            self.active.clear();
            let patch = self.parser.append(now);
            self.apply(patch, &mut updates);
        }
        self.delta(updates)
    }

    fn delta(&self, updates: Vec<(u64, Arc<str>)>) -> MarkdownDelta {
        let mut keys = Vec::with_capacity(self.committed.len() + self.active.len());
        keys.extend(self.committed.iter().map(|(id, _)| *id));
        keys.extend(self.active.iter().map(|(id, _)| *id));
        MarkdownDelta { keys, updates }
    }

    fn apply(&mut self, patch: Patch, updates: &mut Vec<(u64, Arc<str>)>) {
        for block in patch.newly_committed {
            let html: Arc<str> = Arc::from(block.html);
            let previous_active = self
                .active
                .iter()
                .find(|(id, _)| *id == block.id)
                .map(|(_, html)| Arc::clone(html));
            self.active.retain(|(id, _)| *id != block.id);
            if let Some(pos) = self.committed.iter().position(|(id, _)| *id == block.id) {
                if self.committed[pos].1.as_ref() != html.as_ref() {
                    self.committed[pos].1 = Arc::clone(&html);
                    updates.push((block.id, html));
                }
            } else {
                let same = previous_active
                    .as_ref()
                    .is_some_and(|old| old.as_ref() == html.as_ref());
                let retained = if same {
                    previous_active.unwrap_or_else(|| Arc::clone(&html))
                } else {
                    updates.push((block.id, Arc::clone(&html)));
                    html
                };
                self.committed.push((block.id, retained));
            }
        }

        let old_active: HashMap<u64, Arc<str>> = self.active.drain(..).collect();
        let committed_ids: HashSet<u64> = self.committed.iter().map(|(id, _)| *id).collect();
        for block in patch.active {
            if committed_ids.contains(&block.id) {
                continue;
            }
            let html: Arc<str> = Arc::from(block.html);
            let same = old_active
                .get(&block.id)
                .is_some_and(|old| old.as_ref() == html.as_ref());
            let retained = if same {
                old_active
                    .get(&block.id)
                    .cloned()
                    .unwrap_or_else(|| Arc::clone(&html))
            } else {
                updates.push((block.id, Arc::clone(&html)));
                html
            };
            self.active.push((block.id, retained));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html_for(doc: &MarkdownDoc, id: u64) -> String {
        doc.committed
            .iter()
            .chain(doc.active.iter())
            .find(|(key, _)| *key == id)
            .map(|(_, html)| html.to_string())
            .unwrap_or_default()
    }

    #[test]
    fn growth_appends_and_commits_with_stable_ids() {
        let mut doc = MarkdownDoc::new();
        let a = doc.sync("# Hello **wor");
        assert_eq!(a.keys, vec![0]);
        assert!(html_for(&doc, 0).contains("**wor"));

        let b = doc.sync("# Hello **world**\n\n- one");
        assert_eq!(b.keys, vec![0, 1]);
        assert!(html_for(&doc, 0).contains("<strong>world</strong>"));
        assert!(html_for(&doc, 1).contains("<li>one</li>"));
        // The heading moved active → committed with its final inline HTML; the list is the new
        // active block, and later growth updates only the list.
        assert!(b.updates.iter().any(|(id, _)| *id == 0));
        assert!(b.updates.iter().any(|(id, _)| *id == 1));

        let c = doc.sync("# Hello **world**\n\n- one\n- two");
        assert_eq!(c.keys, vec![0, 1]);
        assert!(html_for(&doc, 1).contains("<li>two</li>"));
        assert_eq!(c.updates.len(), 1);
        assert_eq!(c.updates[0].0, 1);
    }

    #[test]
    fn gfm_tables_autolinks_and_task_lists_render() {
        let mut doc = MarkdownDoc::new();
        doc.sync("| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n\n~~gone~~ http://example.com");
        let all = doc
            .committed
            .iter()
            .chain(doc.active.iter())
            .map(|(_, h)| h.to_string())
            .collect::<String>();
        assert!(all.contains("<table>"), "{all}");
        assert!(all.contains("type=\"checkbox\""), "{all}");
        assert!(all.contains("<del>gone</del>"), "{all}");
        assert!(all.contains("href=\"http://example.com\""), "{all}");
    }

    #[test]
    fn a_non_prefix_change_resets_and_refeeds() {
        let mut doc = MarkdownDoc::new();
        doc.sync("# old heading\n\nparagraph");
        let d = doc.sync("plain replacement");
        assert_eq!(d.keys, vec![0]);
        assert_eq!(doc.active.len(), 1);
        assert!(html_for(&doc, 0).contains("plain replacement"));
        assert!(!html_for(&doc, 0).contains("old heading"));

        let empty = doc.sync("");
        assert!(empty.keys.is_empty());
        assert!(empty.updates.is_empty());
    }

    #[test]
    fn duplicate_sync_is_a_noop() {
        let mut doc = MarkdownDoc::new();
        let first = doc.sync("hello");
        let second = doc.sync("hello");
        assert_eq!(first.keys, second.keys);
        assert!(second.updates.is_empty());
    }
}
