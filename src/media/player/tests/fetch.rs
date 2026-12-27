use super::*;
use crate::media::player::source::ByteReader;
use servo_media::player::SeekLock;
use std::io::{Read, Seek, SeekFrom};
use std::thread::JoinHandle;

const TOTAL_LEN: u64 = 1000;
const JUMP: u64 = 500;
const SERVED: [u8; 4] = [1, 2, 3, 4];

/// A player whose decoder thread has already failed out on junk input, so
/// nothing consumes the byte buffer while a test inspects it.
fn dead_player(stream_type: StreamType) -> SdlPlayer {
    let (player, events) = new_player(stream_type, None);
    player.push_data(b"not audio at all".to_vec()).unwrap();
    player.end_of_stream().unwrap();
    wait_for("probe failure", || {
        has(&events, |e| matches!(e, PlayerEvent::Error(_)))
    });
    lock(&player.shared.stream).eos = false;
    player
}

/// Seekable input applies backpressure past the cap — the element cancels
/// the fetch on this error and the refetch protocol takes over.
#[test]
fn push_backpressure_on_seekable_input() {
    let player = dead_player(StreamType::Seekable);
    let already = lock(&player.shared.stream).data.len();
    player
        .push_data(vec![0; BYTE_HIGH_WATER - already])
        .unwrap();
    assert_eq!(player.push_data(vec![0]), Err(PlayerError::EnoughData));
    assert!(lock(&player.shared.stream).stalled);
}

/// A live stream has no refetch, so the oldest bytes are shed instead.
#[test]
fn push_evicts_on_live_input() {
    let player = dead_player(StreamType::Stream);
    let already = lock(&player.shared.stream).data.len();
    player
        .push_data(vec![0; BYTE_HIGH_WATER - already])
        .unwrap();
    player.push_data(vec![0; 1024]).unwrap();
    let stream = lock(&player.shared.stream);
    assert_eq!(stream.data.len(), BYTE_HIGH_WATER);
    assert_eq!(stream.base, 1024);
    assert!(!stream.stalled);
}

/// Player state for a seekable input of [`TOTAL_LEN`] bytes, with no decoder thread.
fn seekable_shared() -> (Arc<Shared>, Events) {
    let (sink, events) = collector();
    let shared = Arc::new(Shared::new(sink));
    lock(&shared.stream).total_len = Some(TOTAL_LEN);
    (shared, events)
}

/// A reader thread that seeks to [`JUMP`] and reads [`SERVED`]'s length from there.
fn jump_read(shared: &Arc<Shared>) -> JoinHandle<[u8; SERVED.len()]> {
    let shared = shared.clone();
    thread::spawn(move || {
        let mut reader = ByteReader {
            shared,
            seekable: true,
        };
        reader.seek(SeekFrom::Start(JUMP)).unwrap();
        let mut buf = [0u8; SERVED.len()];
        reader.read_exact(&mut buf).unwrap();
        buf
    })
}

fn wait_for_seek_data(events: &Mutex<Vec<PlayerEvent>>) -> SeekLock {
    wait_for("SeekData", || {
        has(events, |e| matches!(e, PlayerEvent::SeekData(JUMP, _)))
    });
    events
        .lock()
        .unwrap()
        .iter()
        .find_map(|e| match e {
            PlayerEvent::SeekData(_, lock) => Some(lock.clone()),
            _ => None,
        })
        .expect("waited for SeekData above")
}

/// Unlocks the seek, as the element's `fetch_request` does once it acks, and waits for the
/// `NeedData` that opens the new fetch.
fn unlock_and_wait_for_need_data(lock: SeekLock, events: &Mutex<Vec<PlayerEvent>>) {
    lock.unlock(true);
    wait_for("NeedData after the handshake", || {
        let events = events.lock().unwrap();
        matches!(events.last(), Some(PlayerEvent::NeedData))
    });
}

/// Serves [`SERVED`] into the region and returns what the reader got.
fn serve(shared: &Shared, reader: JoinHandle<[u8; SERVED.len()]>) -> [u8; SERVED.len()] {
    lock(&shared.stream).data.extend_from_slice(&SERVED);
    shared.bytes_cv.notify_all();
    reader.join().unwrap()
}

/// The refetch handshake end to end: a read outside the buffered region
/// emits SeekData, waits for the unlock, re-emits NeedData for the new
/// fetch context, and serves the bytes that then arrive.
#[test]
fn jump_read_runs_the_seek_data_handshake() {
    let (shared, events) = seekable_shared();
    let reader = jump_read(&shared);

    let seek_lock = wait_for_seek_data(&events);
    unlock_and_wait_for_need_data(seek_lock, &events);

    assert_eq!(
        lock(&shared.stream).base,
        JUMP,
        "the region reset to the jump target"
    );
    assert_eq!(serve(&shared, reader), SERVED);
}

/// Bytes and the end the old fetch delivers before the unlock belong to the
/// abandoned offset; none of them may land in the jump target's region.
#[test]
fn refetch_drops_what_the_old_fetch_pushes_before_the_unlock() {
    let (shared, events) = seekable_shared();
    let reader = jump_read(&shared);

    let seek_lock = wait_for_seek_data(&events);
    {
        let mut stream = lock(&shared.stream);
        stream.data.extend_from_slice(&[9; 16]);
        stream.eos = true;
    }
    unlock_and_wait_for_need_data(seek_lock, &events);

    {
        let stream = lock(&shared.stream);
        assert_eq!((stream.base, stream.data.len()), (JUMP, 0));
        assert!(!stream.eos, "the old fetch's end does not end the new one");
    }
    assert_eq!(serve(&shared, reader), SERVED);
}
