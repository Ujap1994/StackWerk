//! The results of a session, so that the app can show, compare and export
//! any of them: the one in use is in memory, the others are stored without
//! loss in the scratch folder and loaded again when they are needed. Each
//! result remembers which stack (frames and alignment) it was made from.

use std::sync::Arc;

use stackwerk_align::StackAlignment;
use stackwerk_fuse::Method;
use stackwerk_io::SourceInfo;

use crate::cache::FrameCache;
use crate::stack::StackResult;

/// Results kept at most; older ones are removed.
pub const HISTORY_LIMIT: usize = 8;

/// One result of the session.
#[derive(Debug)]
struct Entry {
    id: u32,
    /// The stack it was made from (see [`History::add`]).
    stack: u32,
    method: Method,
    alignment: StackAlignment,
    info: SourceInfo,
    has_depth: bool,
    /// In memory while it is in use.
    result: Option<StackResult>,
    /// Where it is stored, once it was stored.
    stored: Option<Arc<FrameCache>>,
}

impl Entry {
    fn name(&self) -> String {
        format!("result-{}", self.id)
    }

    fn depth_name(&self) -> String {
        format!("result-{}-depth", self.id)
    }

    /// Frees the memory, storing the result in `cache` first if it is not
    /// stored yet; false if it could not be stored (it is then lost).
    fn unload(&mut self, cache: &Arc<FrameCache>) -> bool {
        let Some(result) = self.result.take() else {
            return true;
        };
        if self.stored.is_none() {
            let stored = cache.store(&self.name(), &result.image, &result.info)
                && result
                    .depth
                    .as_ref()
                    .is_none_or(|depth| cache.store(&self.depth_name(), depth, &result.info));
            if !stored {
                cache.discard(&self.name());
                return false;
            }
            self.stored = Some(Arc::clone(cache));
        }
        true
    }

    /// The result as stored in `store`; `None` if its files are gone.
    fn read(&self, store: &FrameCache) -> Option<StackResult> {
        let (image, _) = store.fetch(&self.name())?;
        let depth = if self.has_depth {
            Some(store.fetch(&self.depth_name())?.0)
        } else {
            None
        };
        Some(StackResult {
            image,
            depth,
            alignment: self.alignment.clone(),
            info: self.info.clone(),
            method: self.method,
            proxies: None,
        })
    }

    /// Removes the stored files.
    fn discard(&self) {
        if let Some(store) = &self.stored {
            store.discard(&self.name());
            store.discard(&self.depth_name());
        }
    }
}

/// The results of a session, oldest first.
#[derive(Debug, Default)]
pub struct History {
    entries: Vec<Entry>,
    last: u32,
}

impl History {
    /// Adds a result made from stack `stack` as the one in use; the others
    /// are stored in `cache` and freed, and the oldest are removed beyond
    /// [`HISTORY_LIMIT`]. Returns the new result's id.
    pub fn add(&mut self, mut result: StackResult, stack: u32, cache: &Arc<FrameCache>) -> u32 {
        self.unload(cache);
        result.proxies = None;
        self.last += 1;
        self.entries.push(Entry {
            id: self.last,
            stack,
            method: result.method,
            alignment: result.alignment.clone(),
            info: result.info.clone(),
            has_depth: result.depth.is_some(),
            result: Some(result),
            stored: None,
        });
        while self.entries.len() > HISTORY_LIMIT {
            self.entries.remove(0).discard();
        }
        self.last
    }

    /// Frees the memory of every result; results not stored yet are stored
    /// in `cache` (and dropped if that fails).
    pub fn unload(&mut self, cache: &Arc<FrameCache>) {
        self.entries.retain_mut(|entry| entry.unload(cache));
    }

    /// The result `id` (the newest one for `None`) in memory, with the stack
    /// it was made from; the others are unloaded first. `None` if there is
    /// no such result or it cannot be loaded any more (it is then removed).
    pub fn get(&mut self, id: Option<u32>, cache: &Arc<FrameCache>) -> Option<(&StackResult, u32)> {
        let id = match id {
            None => self.entries.last()?.id,
            Some(id) => id,
        };
        let at = self.entries.iter().position(|e| e.id == id)?;
        if self.entries[at].result.is_none() {
            // Only results in memory are unloaded: this one stays in the list,
            // and as it is not in memory, it is stored.
            self.unload(cache);
            let at = self.entries.iter().position(|e| e.id == id)?;
            let entry = &mut self.entries[at];
            entry.result = entry.stored.clone().and_then(|store| entry.read(&store));
            if entry.result.is_none() {
                self.entries.remove(at).discard();
                return None;
            }
        }
        let entry = self.entries.iter().find(|e| e.id == id)?;
        Some((entry.result.as_ref()?, entry.stack))
    }

    /// How the frames of result `id` (the newest for `None`) were aligned.
    #[must_use]
    pub fn alignment(&self, id: Option<u32>) -> Option<&StackAlignment> {
        match id {
            None => self.entries.last(),
            Some(id) => self.entries.iter().find(|e| e.id == id),
        }
        .map(|e| &e.alignment)
    }

    /// The stack result `id` was made from, if there is such a result.
    #[must_use]
    pub fn stack_of(&self, id: u32) -> Option<u32> {
        self.entries.iter().find(|e| e.id == id).map(|e| e.stack)
    }

    /// The ids of the results, oldest first.
    #[must_use]
    pub fn ids(&self) -> Vec<u32> {
        self.entries.iter().map(|e| e.id).collect()
    }

    /// Removes result `id`; false if there is none.
    pub fn remove(&mut self, id: u32) -> bool {
        let Some(at) = self.entries.iter().position(|e| e.id == id) else {
            return false;
        };
        self.entries.remove(at).discard();
        true
    }
}

impl Drop for History {
    fn drop(&mut self) {
        for entry in &self.entries {
            entry.discard();
        }
    }
}
