//! Profile changes between the desktop shell and a disposable UI.
//! The notification is an invalidation, never a copy of the user's data.
//! The receiver reads the latest atomic save, even after several notifications.

use super::*;

pub(super) type Notifier = Arc<dyn Fn(&'static str) + Send + Sync>;

impl Engine {
    /// Keep the scheduled check and the UI's last announced version in sync.
    pub fn refresh_peer_updates(&self) {
        let state = update::load_state(&self.paths().update_state_file());
        *self.inner.update.lock() = state;
    }

    /// Notify the other process after a local save or explicit module rescan.
    /// The callback should enqueue the message without blocking the caller.
    pub fn set_peer_notifier(&self, notify: impl Fn(&'static str) + Send + Sync + 'static) {
        *self.inner.peer.write() = Some(Arc::new(notify));
    }

    pub(super) fn notify_peer(&self, change: &'static str) {
        let peer = self.inner.peer.read().clone();
        if let Some(notify) = peer {
            notify(change);
        }
    }

    /// Apply a settings save from another process. Run on the peer reader,
    /// since the keychain and a module rescan may take time.
    pub fn refresh_from_peer(&self) -> Result<()> {
        let before = self.inner.config.read().clone();
        let loaded = Config::load_checked(&self.paths().config_file())?;
        if loaded.source != ConfigSource::File {
            return Err(Error::Config("could not read the peer's saved settings".into()));
        }
        let mut after = loaded.config;
        after.sanitise();
        // Keep the new keychain bookkeeping too. Resolving into a temporary
        // Config alone could overwrite a key on a subsequent geometry save.
        let store = self.inner.secret_store.read().clone();
        let mut sync = SecretSync::new();
        for problem in sync.resolve(&mut after, &SecretSlot::fixed(), store.as_deref()) {
            tracing::warn!("keychain: {problem}");
        }
        let http = (before.network != after.network).then(|| {
            let mut effective = after.clone();
            self.inner.session.read().apply(&mut effective);
            let (client, problem) = HttpClient::new_or_direct(&effective.network);
            if let Some(e) = problem {
                tracing::warn!("peer proxy settings: {e}");
            }
            client
        });
        {
            let mut cfg = self.inner.config.write();
            // A simultaneous local edit will send its own invalidation.
            if *cfg != before {
                return Ok(());
            }
            *self.inner.secret_sync.lock() = sync;
            if before == after {
                return Ok(());
            }
            *cfg = after.clone();
        }
        self.apply_config_changes(before, after, http, false);
        Ok(())
    }

    /// Rescan without asking the peer to rescan in turn.
    pub fn refresh_peer_modules(&self) {
        self.scan_modules(false);
    }

    /// Keep unsaved local translations when the peer changes history.
    /// Only the UI updates recent dictionary words. Leave them alone
    /// while a local edit (including a clear) is waiting for its save.
    pub fn refresh_peer_history(&self) -> Result<()> {
        let cfg = self.config();
        let writer = self.inner.history_io.lock();
        let mut changed = false;
        let path = self.paths().history_file();
        if cfg.history.enabled && path.try_exists()? {
            let saved = History::load(&path, cfg.history.max_entries)?;
            changed = self.inner.history.lock().adopt_peer(saved);
        }
        let path = self.paths().dictionary_history_file();
        if path.try_exists()? {
            let words: Vec<String> = serde_json::from_slice(&std::fs::read(path)?)?;
            let mut current = self.inner.dictionary_history.lock();
            if !self.inner.saver.lock().dictionary && *current != words {
                *current = words;
                changed = true;
            }
        }
        drop(writer);
        if changed {
            self.emit(Event::HistoryChanged);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_and_modules_follow_saves_without_echoing() {
        let (shell, dir) = crate::tests::engine("peer-settings");
        let ui = Engine::start(shell.paths().clone()).unwrap();
        let (tx, rx) = mpsc::channel();
        shell.set_peer_notifier(move |kind| tx.send(kind).unwrap());
        ui.set_peer_notifier(|_| panic!("echo"));
        let events = ui.subscribe();
        shell.update_config(|cfg| cfg.network.offline_only = true).unwrap();
        assert_eq!(rx.try_recv().unwrap(), "config");
        ui.refresh_from_peer().unwrap();
        assert!(ui.config().network.offline_only);
        assert!(events.try_iter().any(|e| matches!(e, Event::ConfigChanged)));
        ui.refresh_from_peer().unwrap();
        assert!(events.try_recv().is_err());
        shell.reload_modules();
        assert_eq!(rx.try_recv().unwrap(), "modules");
        ui.refresh_peer_modules();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn keychain_changes_are_resolved_even_when_the_file_keeps_the_same_marker() {
        let (shell, dir) = crate::tests::engine("peer-keychain");
        let ui = Engine::start(shell.paths().clone()).unwrap();
        let store = Arc::new(crate::tests::MemoryKeychain::default());
        shell.attach_secret_store(Some(store.clone()));
        ui.attach_secret_store(Some(store));
        for token in ["example-first", "example-replacement"] {
            ui.update_config(|cfg| {
                cfg.general.secret_storage = SecretStorage::System;
                cfg.server.token = token.into();
            })
            .unwrap();
            shell.refresh_from_peer().unwrap();
            assert_eq!(shell.config().server.token, token);
            shell.save_config().unwrap();
            assert!(!std::fs::read_to_string(shell.paths().config_file()).unwrap().contains(token));
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn peer_saves_preserve_unsaved_history_and_propagate_removals() {
        let (shell, dir) = crate::tests::engine("peer-history");
        let ui = Engine::start(shell.paths().clone()).unwrap();
        let result = HistoryResult {
            provider_id: "example".into(),
            from: LangId::ENGLISH,
            to: LangId::RUSSIAN,
            text: "мир".into(),
        };
        let id = ui.inner.history.lock().record("world", result.clone(), 1);
        shell.inner.history.lock().record("peace", result, 2);
        ui.remember_lookup("word");
        ui.save_history().unwrap();
        ui.save_dictionary_history().unwrap();
        shell.set_peer_notifier(|_| panic!("echo"));
        shell.refresh_peer_history().unwrap();
        assert_eq!(shell.history().len(), 2);
        assert_eq!(shell.dictionary_history(), ["word"]);
        ui.remove_history(id);
        ui.clear_dictionary_history();
        ui.flush_history();
        shell.refresh_peer_history().unwrap();
        assert_eq!(shell.history().len(), 1);
        assert_eq!(shell.history()[0].source, "peace");
        assert!(shell.dictionary_history().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
