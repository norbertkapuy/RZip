//! Fast path for full extraction of plain LZMA2 archives.
use super::{MAX_ENTRIES, MEMORY_KIB};
use anyhow::{Context as _, Result, ensure};
use sevenz_rust2::Archive;
use sevenz_turbo::{ArchiveLimits, ArchiveReader, Password};
use std::io::{Read, Seek};
use zipbase::Sink;

pub(super) fn eligible(a: &Archive, sink: &Sink<'_>) -> bool {
    // The second header pass pays off on mixed streams. Retain the old
    // reader for tiny, highly compressed, nearly stored and complex blocks.
    let [block] = a.blocks.as_slice() else {
        return false;
    };
    let [packed] = a.pack_sizes() else {
        return false;
    };
    let size = block.get_unpack_size();
    a.files.len() <= MAX_ENTRIES
        && size >= 4 << 20
        && *packed > size / 16
        && *packed < size - size / 16
        && a.blocks[0].coders.len() == 1
        && a.blocks[0].coders[0].encoder_method_id() == [0x21]
        && a.files
            .iter()
            .all(|e| !e.has_stream || (e.has_crc && sink.wants(&e.name)))
}

pub(super) fn extract(
    source: &mut (impl Read + Seek),
    original: &Archive,
    sink: &mut Sink<'_>,
) -> Result<()> {
    let budget = (MEMORY_KIB as u64) << 10;
    let mut reader = ArchiveReader::with_limits(
        source,
        Password::default(),
        ArchiveLimits::new(budget, budget),
    )
    .context("Hibás 7z-fejléc.")?;
    reader.set_input_complete(true);
    reader.set_thread_count(sink.context().threads().min(4) as u32);
    let parsed = reader.archive();
    ensure!(
        parsed.blocks.len() == 1
            && parsed.blocks[0].coders.len() == 1
            && parsed.blocks[0].coders[0].encoder_method_id() == [0x21]
            && parsed.blocks[0].coders[0].properties() == original.blocks[0].coders[0].properties()
            && parsed.blocks[0].get_unpack_size() == original.blocks[0].get_unpack_size()
            && parsed.pack_sizes() == original.pack_sizes()
            && parsed.pack_pos() == original.pack_pos()
            && original.files.len() == parsed.files.len()
            && original.files.iter().zip(&parsed.files).all(|(a, b)| {
                a.name == b.name
                    && a.has_stream == b.has_stream
                    && a.size == b.size
                    && a.is_directory == b.is_directory
                    && a.has_crc == b.has_crc
                    && a.crc == b.crc
                    && a.windows_attributes == b.windows_attributes
                    && a.is_anti_item == b.is_anti_item
            }),
        "Hibás 7z-fejléc."
    );
    let mut pending = original.files.iter().filter(|e| e.has_stream);
    let mut failure = None;
    let result = reader
        .block_decoder(0)?
        .for_each_entries_direct(&mut |e, r| {
            if !e.has_stream {
                return Ok(true);
            }
            let mut job = || -> Result<()> {
                ensure!(
                    pending
                        .next()
                        .is_some_and(|expected| expected.name == e.name),
                    "Hibás 7z-fejléc."
                );
                ensure!(
                    sink.begin(&e.name, false, Some(e.size))?,
                    "Hibás 7z-fejléc."
                );
                ensure!(
                    r.write_rest(sink)? == e.size,
                    "Nem olvasható vagy sérült a 7z-adatblokk."
                );
                Ok(())
            };
            if let Err(err) = job() {
                failure = Some(err);
                return Ok(false);
            }
            Ok(true)
        });
    sink.check()?;
    if let Some(err) = failure {
        return Err(err);
    }
    ensure!(
        result.context("Nem olvasható vagy sérült a 7z-adatblokk.")? && pending.next().is_none(),
        "Hibás 7z-fejléc."
    );
    Ok(())
}
