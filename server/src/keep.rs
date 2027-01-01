//! Songs she has learnt, in lance-graph's cycle store.
//!
//! Every note is a row of 512 bytes, as `strada::graph` carves it. Saving a song is one
//! cycle and so one version of the store; the song is the owner, a note is a row. The
//! last cycle of an owner is the song as it is now, and the ones before stay as history.
//! The writer is lance-graph's own, and there is one of it, on a thread of its own.

use lance_graph::graph::cycle_sink::LanceCycleWriter;
use lance_graph_planner::persist_sink::{CycleFrame, CycleId, SweepSlot, WalSink, persist_cycle};
use std::collections::BTreeMap;
use tokio::sync::{mpsc, oneshot};

/// Bytes of a row.
pub const ROW: usize = 512;
/// Rows a song may have. A note an eighth of a second long, for an hour and a half.
pub const ROWS: usize = 1 << 16;
/// Songs the store takes.
const SONGS: usize = 1000;
/// Classid of row 0: the plain concept, V3, facet 32. See `strada::graph`.
const RECORDING: u32 = 0x1020;

/// A song in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    /// What it is found by: the recording's own line, as a number.
    pub id: u32,
    /// Notes in it.
    pub notes: usize,
    /// How often it was saved.
    pub saved: usize,
    /// Row 0, which has the title.
    pub first: Vec<u8>,
    cycle: CycleId,
}

/// Why something was not kept or found, in words.
pub type Refusal = String;

/// The store.
pub struct Store {
    writer: LanceCycleWriter,
    songs: BTreeMap<u32, Song>,
    cycle: u64,
    position: u64,
}

/// The id of a song, if these bytes are one.
pub fn id_of(rows: &[u8]) -> Result<u32, Refusal> {
    if rows.len() < 2 * ROW || !rows.len().is_multiple_of(ROW) || rows.len() > ROWS * ROW {
        return Err("This is not a song of Strada.".into());
    }
    let word = |at: usize| u32::from_le_bytes([rows[at], rows[at + 1], rows[at + 2], rows[at + 3]]);
    // the keys of a recording's notes begin with the recording
    let same = |r: &[u8]| r[4..8] == rows[4..8];
    if word(0) != RECORDING || !rows.chunks_exact(ROW).all(same) {
        return Err("This is not a song of Strada.".into());
    }
    Ok(word(4))
}

impl Store {
    /// Open what is there, or begin.
    pub async fn open(path: &str) -> Result<Self, Refusal> {
        let say = |e: &dyn std::fmt::Debug| format!("{e:?}");
        let mut writer = LanceCycleWriter::open(path).await.map_err(|e| say(&e))?;
        writer.bootstrap().await.map_err(|e| say(&e))?;
        let mut store = Store { writer, songs: BTreeMap::new(), cycle: 0, position: 0 };
        let landed = store.writer.scan_sealed(None).await.map_err(|e| say(&e))?;
        let mut cycles: BTreeMap<u64, (u32, usize)> = BTreeMap::new();
        for l in &landed {
            cycles.entry(l.cycle.0).or_insert((l.slot.owner, 0)).1 += 1;
            store.position = store.position.max(l.slot.stream_position + 1);
        }
        for (cycle, (id, rows)) in cycles {
            let saved = store.songs.get(&id).map_or(0, |s| s.saved) + 1;
            store.songs.insert(id, Song { id, notes: rows - 1, saved, first: Vec::new(), cycle: CycleId(cycle) });
            store.cycle = cycle + 1;
        }
        for id in store.songs.keys().copied().collect::<Vec<_>>() {
            let first = store.read(id).await?[..ROW].to_vec();
            store.songs.get_mut(&id).expect("just listed").first = first;
        }
        Ok(store)
    }

    /// All of them.
    pub fn songs(&self) -> Vec<Song> {
        self.songs.values().cloned().collect()
    }

    /// Keep a song, or a newer state of one.
    pub async fn save(&mut self, rows: &[u8]) -> Result<Song, Refusal> {
        let id = id_of(rows)?;
        if !self.songs.contains_key(&id) && self.songs.len() >= SONGS {
            return Err("There is no room for another song.".into());
        }
        let cycle = CycleId(self.cycle);
        let casts = rows.chunks_exact(ROW).enumerate().map(|(row, payload)| SweepSlot {
            cycle,
            stream_position: self.position + row as u64,
            owner: id,
            row: row as u64,
            paired_move: None,
            payload: payload.to_vec(),
        });
        let frame = CycleFrame::new(cycle, self.writer.head());
        persist_cycle(&mut self.writer, frame, casts.collect()).await.map_err(|e| format!("Not saved: {e:?}"))?;
        let n = rows.len() / ROW;
        self.cycle += 1;
        self.position += n as u64;
        let saved = self.songs.get(&id).map_or(0, |s| s.saved) + 1;
        let song = Song { id, notes: n - 1, saved, first: rows[..ROW].to_vec(), cycle };
        self.songs.insert(id, song.clone());
        Ok(song)
    }

    /// The rows of a song as it was last saved.
    pub async fn read(&self, id: u32) -> Result<Vec<u8>, Refusal> {
        let song = self.songs.get(&id).ok_or("There is no such song.")?;
        let image = self.writer.scan_image(song.cycle).await.map_err(|e| format!("Not read: {e:?}"))?;
        if image.len() != song.notes + 1 {
            return Err("The song is not complete.".into());
        }
        Ok(image.into_values().flatten().collect())
    }
}

enum Ask {
    Songs(oneshot::Sender<Vec<Song>>),
    Save(Vec<u8>, oneshot::Sender<Result<Song, Refusal>>),
    Read(u32, oneshot::Sender<Result<Vec<u8>, Refusal>>),
}

/// The way to the store from anywhere.
#[derive(Clone)]
pub struct Keeper(mpsc::Sender<Ask>);

impl Keeper {
    /// Open the store on a thread of its own: its writer does not move between threads.
    pub async fn open(path: String) -> Result<Self, Refusal> {
        let (send, mut asked) = mpsc::channel(8);
        let (opened, ready) = oneshot::channel();
        std::thread::spawn(move || {
            let run = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
            run.block_on(async {
                let mut store = match Store::open(&path).await {
                    Ok(s) => s,
                    Err(e) => return drop(opened.send(Err(e))),
                };
                drop(opened.send(Ok(())));
                while let Some(ask) = asked.recv().await {
                    match ask {
                        Ask::Songs(to) => drop(to.send(store.songs())),
                        Ask::Save(rows, to) => drop(to.send(store.save(&rows).await)),
                        Ask::Read(id, to) => drop(to.send(store.read(id).await)),
                    }
                }
            });
        });
        ready.await.map_err(|_| "The store did not open.")??;
        Ok(Keeper(send))
    }

    async fn ask<T>(&self, what: impl FnOnce(oneshot::Sender<T>) -> Ask) -> Result<T, Refusal> {
        let (to, back) = oneshot::channel();
        let gone = "The store is closed.";
        self.0.send(what(to)).await.map_err(|_| gone)?;
        back.await.map_err(|_| gone.into())
    }

    /// See [`Store::songs`].
    pub async fn songs(&self) -> Result<Vec<Song>, Refusal> {
        self.ask(Ask::Songs).await
    }

    /// See [`Store::save`].
    pub async fn save(&self, rows: Vec<u8>) -> Result<Song, Refusal> {
        self.ask(|to| Ask::Save(rows, to)).await?
    }

    /// See [`Store::read`].
    pub async fn read(&self, id: u32) -> Result<Vec<u8>, Refusal> {
        self.ask(|to| Ask::Read(id, to)).await?
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A recording with `n` notes whose bytes say which and how they are.
    pub(crate) fn song(id: u32, n: u8, how: u8) -> Vec<u8> {
        let mut rows = vec![0; (usize::from(n) + 1) * ROW];
        for (i, r) in rows.chunks_exact_mut(ROW).enumerate() {
            r[..4].copy_from_slice(&if i == 0 { RECORDING } else { 0x1000 }.to_le_bytes());
            r[4..8].copy_from_slice(&id.to_le_bytes());
            r[100] = i as u8;
            r[101] = how;
        }
        rows
    }

    #[tokio::test]
    async fn songs_are_there_again_after_a_restart_and_the_newest_state_counts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("songs.lance").to_str().unwrap().to_owned();
        {
            let mut s = Store::open(&path).await.unwrap();
            assert!(s.songs().is_empty());
            s.save(&song(7, 20, 1)).await.unwrap();
            s.save(&song(8, 5, 1)).await.unwrap();
            // practised and saved again, with fewer notes
            assert_eq!(s.save(&song(7, 12, 2)).await.unwrap().saved, 2);
        }
        let mut s = Store::open(&path).await.unwrap();
        let list: Vec<_> = s.songs().iter().map(|s| (s.id, s.notes, s.saved)).collect();
        assert_eq!(list, [(7, 12, 2), (8, 5, 1)]);
        assert_eq!(s.read(7).await.unwrap(), song(7, 12, 2));
        assert_eq!(s.read(8).await.unwrap(), song(8, 5, 1));
        // and goes on from there
        s.save(&song(9, 3, 3)).await.unwrap();
        assert_eq!(s.read(9).await.unwrap(), song(9, 3, 3));
        assert!(s.read(10).await.is_err());
    }

    #[test]
    fn what_is_no_song_is_refused() {
        let good = song(7, 3, 1);
        assert_eq!(id_of(&good), Ok(7));
        let mut other = good.clone();
        other[2 * ROW + 4] = 9; // a note of another recording
        for bad in [&good[..ROW], &good[..good.len() - 1], &[0; 2 * ROW][..], &other] {
            assert!(id_of(bad).is_err());
        }
    }
}
