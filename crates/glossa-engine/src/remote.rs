//! Private transport for two processes of the same desktop build. Keep
//! slots, streaming callbacks and history in the client. Only provider work
//! crosses the pipe, on the same workers used by the single-process UI.

use super::*;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::sync::OnceLock;

type ReplyChannel = mpsc::SyncSender<(Answer, Vec<u8>)>;
type SendFrame = Arc<dyn Fn(Vec<u8>) + Send + Sync>;

#[derive(Default)]
pub(super) struct Jobs {
    pub client: OnceLock<Client>,
    running: Mutex<HashMap<u64, CancelToken>>,
}

pub(super) struct Client {
    send: SendFrame,
    next: AtomicU64,
    replies: Mutex<HashMap<u64, ReplyChannel>>,
}

#[derive(Serialize, Deserialize)]
enum Request {
    Translate(String, LangPair, TranslateOptions, bool),
    Lookup(String, LangPair, Option<String>),
    Recognize(RecognizeOptions),
    Speak(String, LangId, Option<bool>),
    Detect(String),
    WarmUp,
    Cancel,
}

#[derive(Serialize, Deserialize)]
enum Answer {
    Progress(String),
    Translation(Box<TranslationOutcome>),
    Article(Box<Article>),
    Recognized(Box<Recognition>),
    Audio(String),
    Detection(Detection),
    Failed(Error),
}

#[derive(Serialize, Deserialize)]
struct Recognition {
    ocr: OcrResult,
    translation_error: Option<Error>,
    translation: Option<TranslationOutcome>,
    blocks: Vec<TranslatedBlock>,
}

// Keep binary data (especially full-screen PNGs) in its original allocation.
// Append the small JSON envelope and its length, without base64 expansion.
fn encode(id: u64, message: impl Serialize, mut data: Vec<u8>) -> Result<Vec<u8>> {
    let start = data.len();
    serde_json::to_writer(&mut data, &(id, message))?;
    let size = u32::try_from(data.len() - start).map_err(|_| invalid())?;
    data.extend_from_slice(&size.to_le_bytes());
    Ok(data)
}

fn decode<T: DeserializeOwned>(mut data: Vec<u8>) -> Result<(u64, T, Vec<u8>)> {
    let end = data.len().checked_sub(4).ok_or_else(invalid)?;
    let len = u32::from_le_bytes(data[end..].try_into().unwrap()) as usize;
    let start = end.checked_sub(len).ok_or_else(invalid)?;
    let (id, message) = serde_json::from_slice(&data[start..end])?;
    data.truncate(start);
    Ok((id, message, data))
}

fn invalid() -> Error {
    Error::Internal("invalid desktop job message".into())
}

fn portable(e: Error) -> Error {
    match e {
        Error::Io(_) | Error::Json(_) => Error::Platform(e.to_string()),
        _ => e,
    }
}

impl Client {
    fn call(
        &self,
        req: Request,
        data: Vec<u8>,
        cancel: &CancelToken,
        progress: Option<&Progress>,
    ) -> Result<(Answer, Vec<u8>)> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let frame = encode(id, req, data)?;
        let (tx, rx) = mpsc::sync_channel(2);
        self.replies.lock().insert(id, tx);
        (self.send)(frame);
        let result = loop {
            if cancel.is_cancelled() {
                if let Ok(frame) = encode(id, Request::Cancel, vec![]) {
                    (self.send)(frame);
                }
                break Err(Error::Cancelled);
            }
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok((Answer::Progress(text), _)) => {
                    if let Some(p) = progress {
                        (p.0)(&text);
                    }
                }
                Ok((Answer::Failed(e), _)) => break Err(e),
                Ok(reply) => break Ok(reply),
                Err(mpsc::RecvTimeoutError::Disconnected) => break Err(invalid()),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        };
        self.replies.lock().remove(&id);
        result
    }

    pub fn translate(
        &self,
        text: &str,
        pair: LangPair,
        opts: &TranslateOptions,
        cancel: &CancelToken,
    ) -> Result<TranslationOutcome> {
        let request = Request::Translate(text.into(), pair, opts.clone(), opts.progress.is_some());
        match self.call(request, vec![], cancel, opts.progress.as_ref())?.0 {
            Answer::Translation(out) => Ok(*out),
            _ => Err(invalid()),
        }
    }

    pub fn lookup(&self, text: &str, pair: LangPair, provider: Option<&str>, cancel: &CancelToken) -> Result<Article> {
        let request = Request::Lookup(text.into(), pair, provider.map(String::from));
        match self.call(request, vec![], cancel, None)?.0 {
            Answer::Article(a) => Ok(*a),
            _ => Err(invalid()),
        }
    }

    pub fn recognize(&self, image: Vec<u8>, opts: &RecognizeOptions, cancel: &CancelToken) -> Result<OcrOutcome> {
        match self.call(Request::Recognize(opts.clone()), image, cancel, None)?.0 {
            Answer::Recognized(r) => Ok(OcrOutcome {
                ocr: r.ocr,
                translation_error: r.translation_error.map(Arc::new),
                translation: r.translation,
                blocks: r.blocks,
            }),
            _ => Err(invalid()),
        }
    }

    pub fn warm_up(&self) {
        if let Ok(frame) = encode(0, Request::WarmUp, vec![]) {
            (self.send)(frame);
        }
    }

    pub fn speak(&self, text: &str, lang: LangId, slow: Option<bool>, cancel: &CancelToken) -> Result<Audio> {
        match self.call(Request::Speak(text.into(), lang, slow), vec![], cancel, None)? {
            (Answer::Audio(mime), bytes) => Ok(Audio { mime, bytes }),
            _ => Err(invalid()),
        }
    }

    pub fn detect(&self, text: &str) -> Result<Detection> {
        match self.call(Request::Detect(text.into()), vec![], &CancelToken::new(), None)?.0 {
            Answer::Detection(d) => Ok(d),
            _ => Err(invalid()),
        }
    }
}

impl Engine {
    /// Dropping the window process would interrupt these local operations.
    pub fn window_jobs_running(&self) -> bool {
        self.inner.remote.client.get().is_some_and(|c| !c.replies.lock().is_empty())
            || self.inner.asset_jobs.lock().values().any(|j| j.state.lock().running)
            || self.inner.python_jobs.lock().values().any(|j| j.state.lock().running)
            || self.update_check_running()
    }

    /// Set once before the UI starts. The sender queues frames for a writer
    /// thread. A broken transport must end the UI session.
    pub fn set_remote_jobs(&self, send: impl Fn(Vec<u8>) + Send + Sync + 'static) {
        self.inner.remote.client.get_or_init(|| Client {
            send: Arc::new(send),
            next: AtomicU64::new(1),
            replies: Mutex::default(),
        });
    }

    /// Deliver one complete reply to the worker that requested it.
    pub fn receive_remote_job(&self, reply: Vec<u8>) {
        let Some(client) = self.inner.remote.client.get() else { return };
        let Ok((id, answer, data)) = decode(reply) else {
            tracing::warn!("invalid desktop job reply");
            client.replies.lock().clear();
            return;
        };
        if id == 0 {
            client.replies.lock().clear();
            return;
        }
        let channel = client.replies.lock().get(&id).cloned();
        if let Some(tx) = channel {
            // Progress contains the entire prefix and can be skipped if the
            // worker is behind. Always deliver the final result.
            if matches!(answer, Answer::Progress(_)) {
                let _ = tx.try_send((answer, data));
            } else {
                let _ = tx.send((answer, data));
            }
        }
    }

    /// Cancel work abandoned by a closing UI before admitting a new one.
    pub fn cancel_remote_jobs(&self) {
        for (_, token) in self.inner.remote.running.lock().drain() {
            token.cancel();
        }
    }

    /// Dispatch on the resident engine. Each send closure belongs to this
    /// session alone, so a late reply cannot reach a new window process.
    pub fn serve_remote_job(&self, request: Vec<u8>, send: impl Fn(Vec<u8>) + Send + Sync + 'static) {
        let Ok((id, request, data)) = decode(request) else {
            tracing::warn!("invalid desktop job request");
            // No recoverable id. Release all waiters instead of leaving a
            // window busy indefinitely. Zero is reserved for this signal.
            if let Ok(frame) = encode(0, Answer::Failed(invalid()), vec![]) {
                send(frame);
            }
            return;
        };
        match request {
            Request::Cancel => {
                if let Some(token) = self.inner.remote.running.lock().remove(&id) {
                    token.cancel();
                }
                return;
            }
            Request::WarmUp => return self.warm_up_ocr(),
            _ => {}
        }
        let cancel = CancelToken::new();
        self.inner.remote.running.lock().insert(id, cancel.clone());
        let me = self.clone();
        let send: SendFrame = Arc::new(send);
        let writer = send.clone();
        self.spawn_or(
            "desktop-job",
            move || {
                let result = catch_panic("desktop job", || me.execute_job(id, request, data, &cancel, writer.clone()));
                // The next UI can reuse an id after disconnect. Cancellation
                // and removal are atomic with respect to the session change.
                {
                    let mut running = me.inner.remote.running.lock();
                    if cancel.is_cancelled() {
                        return;
                    }
                    running.remove(&id);
                }
                reply(id, result, &writer);
            },
            |e| {
                self.inner.remote.running.lock().remove(&id);
                reply(id, Err(e), &send);
            },
        );
    }

    fn execute_job(
        &self,
        id: u64,
        req: Request,
        data: Vec<u8>,
        cancel: &CancelToken,
        send: SendFrame,
    ) -> Result<(Answer, Vec<u8>)> {
        let answer = match req {
            Request::Translate(text, pair, mut opts, stream) => {
                if stream {
                    let token = cancel.clone();
                    opts.progress = Some(Progress::new(move |text| {
                        if !token.is_cancelled() {
                            reply(id, Ok((Answer::Progress(text.into()), vec![])), &send);
                        }
                    }));
                }
                Answer::Translation(Box::new(self.translate_with(&text, pair, &opts, cancel)?))
            }
            Request::Lookup(text, pair, provider) => {
                Answer::Article(Box::new(self.lookup(&text, pair, provider.as_deref(), cancel)?))
            }
            Request::Recognize(opts) => {
                let OcrOutcome { ocr, translation_error, translation, blocks } =
                    self.recognize_with(data, &opts, cancel)?;
                let translation_error = translation_error
                    .map(|e| Arc::try_unwrap(e).map(portable).unwrap_or_else(|e| Error::Platform(e.to_string())));
                Answer::Recognized(Box::new(Recognition { ocr, translation_error, translation, blocks }))
            }
            Request::Speak(text, lang, slow) => {
                let audio = self.speak_with(&text, lang, slow, cancel)?;
                return Ok((Answer::Audio(audio.mime), audio.bytes));
            }
            Request::Detect(text) => Answer::Detection(self.detect(&text)?),
            _ => return Err(invalid()),
        };
        Ok((answer, vec![]))
    }
}

fn reply(id: u64, result: Result<(Answer, Vec<u8>)>, send: &SendFrame) {
    let (answer, data) = result.unwrap_or_else(|e| (Answer::Failed(portable(e)), vec![]));
    if let Ok(frame) = encode(id, answer, data).or_else(|_| encode(id, Answer::Failed(invalid()), vec![])) {
        send(frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::engine;

    #[test]
    fn binary_frames_preserve_the_image_and_partial_recognition() {
        let image = vec![0, 255, 1, 128, 0];
        let opts = RecognizeOptions { in_place: true, smart_direction: true, ..Default::default() };
        let frame = encode(91, Request::Recognize(opts), image.clone()).unwrap();
        let (id, Request::Recognize(opts), data) = decode(frame).unwrap() else { panic!() };
        assert_eq!((id, data), (91, image));
        assert!(opts.in_place && opts.smart_direction);
        assert!(decode::<Request>(vec![255; 4]).is_err());
        let reply = Answer::Recognized(Box::new(Recognition {
            ocr: OcrResult::default(),
            translation_error: Some(Error::NoProvider("translation")),
            translation: None,
            blocks: vec![TranslatedBlock::default()],
        }));
        let (_, Answer::Recognized(out), _) = decode(encode(91, reply, vec![]).unwrap()).unwrap() else { panic!() };
        assert!(matches!(out.translation_error, Some(Error::NoProvider("translation"))));
        assert!(out.blocks[0].lines.is_empty());
    }

    #[test]
    fn remote_failure_returns_to_the_requesting_slot() {
        let (ui, ui_dir) = engine("rpc-client");
        let (host, host_dir) = engine("rpc-host");
        let weak = Arc::downgrade(&ui.inner);
        let (tx, rx) = mpsc::channel();
        ui.set_remote_jobs(move |request| {
            let client = weak.clone();
            let tx = tx.clone();
            host.serve_remote_job(request, move |reply| {
                tx.send(()).unwrap();
                Engine { inner: client.upgrade().unwrap() }.receive_remote_job(reply);
            });
        });
        let events = ui.subscribe();
        let pair = LangPair::new(LangId::ENGLISH, LangId::RUSSIAN);
        let id = ui.translate_async(Slot::Main, String::new(), pair, TranslateOptions::default());
        let timeout = Duration::from_secs(5);
        rx.recv_timeout(timeout).unwrap();
        assert!(matches!(events.recv_timeout(timeout), Ok(Event::Started { slot: Slot::Main, job }) if job == id));
        let Ok(Event::Translated { slot: Slot::Main, job, result: Err(e) }) = events.recv_timeout(timeout) else {
            panic!("missing translation failure");
        };
        assert_eq!(job, id);
        assert!(matches!(*e, Error::EmptyInput));
        std::fs::remove_dir_all(ui_dir).ok();
        std::fs::remove_dir_all(host_dir).ok();
    }

    #[test]
    fn streaming_prefix_and_final_translation_reach_the_client() {
        let (ui, dir) = engine("rpc-stream");
        let weak = Arc::downgrade(&ui.inner);
        ui.set_remote_jobs(move |request| {
            let (id, Request::Translate(source, pair, _, true), _) = decode(request).unwrap() else { panic!() };
            let ui = Engine { inner: weak.upgrade().unwrap() };
            ui.receive_remote_job(encode(id, Answer::Progress("hel".into()), vec![]).unwrap());
            let answer = Answer::Translation(Box::new(TranslationOutcome {
                translation: glossa_core::Translation { text: "hello".into(), ..Default::default() },
                source,
                pair,
                detected: None,
                back: None,
                failed: vec![],
                truncated: false,
            }));
            ui.receive_remote_job(encode(id, answer, vec![]).unwrap());
        });
        let (tx, rx) = mpsc::channel();
        let opts = TranslateOptions {
            progress: Some(Progress::new(move |text| tx.send(text.to_owned()).unwrap())),
            ..Default::default()
        };
        let pair = LangPair::new(LangId::RUSSIAN, LangId::ENGLISH);
        let result = ui.translate("test", pair, &opts).unwrap();
        assert_eq!(rx.try_recv().unwrap(), "hel");
        assert_eq!(result.translation.text, "hello");
        assert_eq!(result.pair, pair);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cancelled_worker_forwards_the_id_and_stops_waiting() {
        let (tx, rx) = mpsc::channel();
        let client = Client {
            send: Arc::new(move |frame| tx.send(frame).unwrap()),
            next: AtomicU64::new(8),
            replies: Mutex::default(),
        };
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let worker = std::thread::spawn(move || {
            assert!(matches!(client.call(Request::Detect("text".into()), vec![], &token, None), Err(Error::Cancelled)));
            assert!(client.replies.lock().is_empty());
        });
        let frame = || decode(rx.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
        assert!(matches!(frame(), (8, Request::Detect(_), _)));
        cancel.cancel();
        assert!(matches!(frame(), (8, Request::Cancel, _)));
        worker.join().unwrap();
    }
}
