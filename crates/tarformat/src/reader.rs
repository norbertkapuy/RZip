use anyhow::Result;
use sirocco::inflate::Reader;
use std::io::{self, BufRead, Cursor, Read};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

// sirocco validates one member at a time, leaving the next header buffered.
pub(super) struct Gzip<R>(Option<Reader<R>>);
impl<R: BufRead> Gzip<R> {
    pub fn new(src: R) -> Self {
        Self(Some(Reader::new(sirocco::Format::Gzip, src)))
    }
}
impl<R: BufRead> Read for Gzip<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while let Some(reader) = self.0.as_mut() {
            let n = reader.read(buf)?;
            if n != 0 || buf.is_empty() || reader.get_mut().fill_buf()?.is_empty() {
                return Ok(n);
            }
            *self = Self::new(self.0.take().unwrap().into_inner());
        }
        Ok(0)
    }
}

// Keep decoding while Sink writes the previous buffer. Both channel ends
// live inside the scope so cancellation or a failed write releases the worker.
pub(super) struct Pipe {
    ready: Receiver<io::Result<Vec<u8>>>,
    free: SyncSender<Vec<u8>>,
    current: Cursor<Vec<u8>>,
    done: bool,
}

impl Read for Pipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done || buf.is_empty() {
            return Ok(0);
        }
        if self.current.position() as usize == self.current.get_ref().len() {
            let next = self.ready.recv().map_err(io::Error::other)??;
            if next.is_empty() {
                self.done = true;
                return Ok(0);
            }
            let old = std::mem::replace(&mut self.current, Cursor::new(next));
            if !old.get_ref().is_empty() {
                let _ = self.free.send(old.into_inner());
            }
        }
        self.current.read(buf)
    }
}

pub(super) fn pipeline(
    mut decoder: impl Read + Send,
    consume: impl FnOnce(Pipe) -> Result<()>,
) -> Result<()> {
    const SIZE: usize = 512 << 10;
    std::thread::scope(|scope| {
        let (send, ready) = sync_channel(2);
        let (free, reuse) = sync_channel::<Vec<u8>>(2);
        for _ in 0..2 {
            free.send(Vec::new()).map_err(io::Error::other)?;
        }
        scope.spawn(move || {
            while let Ok(mut buf) = reuse.recv() {
                buf.resize(SIZE, 0);
                let mut n = 0;
                while n < SIZE {
                    match decoder.read(&mut buf[n..]) {
                        Ok(0) => break,
                        Ok(count) => n += count,
                        Err(err) => {
                            let _ = send.send(Err(err));
                            return;
                        }
                    }
                }
                buf.truncate(n);
                if send.send(Ok(buf)).is_err() || n == 0 {
                    break;
                }
            }
        });
        consume(Pipe {
            ready,
            free,
            current: Cursor::default(),
            done: false,
        })
    })
}
