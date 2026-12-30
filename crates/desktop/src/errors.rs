//! Translate each engine context separately, preserving paths and OS errors.
pub fn describe(error: &anyhow::Error) -> String {
    if crate::settings::hungarian() {
        return format!("{error:#}");
    }
    error
        .chain()
        .map(|cause| english(&cause.to_string()))
        .collect::<Vec<_>>()
        .join(": ")
}
fn english(message: &str) -> String {
    match message {
        "A TAR-mappa adatokkal rendelkezik." => "A TAR directory entry contains data.",
        "Archívum" => "Archive",
        "Hiányzó vagy nem UTF-8 fájlnév." => "Missing filename or invalid UTF-8.",
        "Túl nagy bemenet." => "Input too large.",
        "Túl sok fájl." => "Too many files.",
        "Válasszon legalább egy fájlt vagy mappát." => "Select at least one file or folder.",
        "A formátum csak olvasásra használható." => "This format is read-only.",
        "Válasszon egy archívumfájlt." => "Choose an archive file.",
        "Ismeretlen archívumformátum." => "Unknown archive format.",
        "A célmappában nem hozható létre munkakönyvtár." => {
            "Cannot create a working directory in the destination folder."
        }
        "Hibás fájlnév." => "Invalid filename.",
        "A választott formátum csak kibontásra használható." => {
            "This format only supports extraction."
        }
        "A kötetméretet a darabolási módnál adja meg." => {
            "Set volume size under Split archive."
        }
        "Ehhez a formátumhoz nem választható jelszó." => {
            "This format does not support passwords."
        }
        "A jelszó nem lehet üres." => "The password cannot be empty.",
        "ZIP, 7z vagy RAR formátumot és legalább 64 KiB részméretet válasszon." => {
            "Choose ZIP, 7z or RAR and a part size of at least 64 KiB."
        }
        "A ZIP-kötet mérete legfeljebb 4 294 967 295 bájt lehet." => {
            "ZIP volumes cannot exceed 4,294,967,295 bytes."
        }
        "Adjon meg egy fájlnevet." => "Enter a filename.",
        "Az archívum kiterjesztése nem felel meg a formátumnak." => {
            "The extension does not match the archive format."
        }
        "Érvénytelen fájlnév." => "Invalid filename.",
        "Egyetlen fájlt válasszon, mappákhoz használjon TAR-csomagot." => {
            "Select a single file. Use TAR for folders."
        }
        "Váratlan elem a munkamappában." => "Unexpected item in the working directory.",
        "Az egyik kötet meghaladja a mérethatárt." => "A volume exceeds the size limit.",
        "Nem jött létre archívum." => "No archive was created.",
        "Érvénytelen célnév." => "Invalid destination name.",
        "Nem található a célmappa." => "Destination folder not found.",
        "Az archívum nem nyitható meg." => "Cannot open the archive.",
        "Az archívum fejléce nem olvasható." => "Cannot read the archive header.",
        "Hiányos vagy hibás CAB-kötetsorozat." => "Incomplete or invalid CAB volume set.",
        "Érvénytelen CAB-archívum." => "Invalid CAB archive.",
        "Hiányos XAR-fejléc." => "Incomplete XAR header.",
        "Az XAR tartalomjegyzéke meghaladja a 128 MiB-os korlátot." => {
            "The XAR table of contents exceeds 128 MiB."
        }
        "Hibás XAR-fejléc vagy ellenőrző összeg." => "Invalid XAR header or checksum.",
        "Sérült vagy nem támogatott XAR-bejegyzés." => "Damaged or unsupported XAR entry.",
        "Hiányzó XAR-fájlnév." => "Missing XAR filename.",
        "Az XAR-bejegyzés nem bontható ki vagy sérült." => "Damaged or unreadable XAR entry.",
        "Hiányos vagy hibás CPIO-archívum." => "Incomplete or invalid CPIO archive.",
        "Sérült vagy nem támogatott CPIO-bejegyzés." => "Damaged or unsupported CPIO entry.",
        "A CPIO-bejegyzés nem bontható ki." => "Cannot extract the CPIO entry.",
        "Az ISO 9660-lemezkép nem olvasható." => "Cannot read the ISO 9660 image.",
        "Sérült vagy nem támogatott ISO 9660-bejegyzés." => {
            "Damaged or unsupported ISO 9660 entry."
        }
        "Hiányzó ISO 9660-fájlnév." => "Missing ISO 9660 filename.",
        "Az ISO 9660-bejegyzés nem bontható ki." => "Cannot extract the ISO 9660 entry.",
        "A fájlnév nem érvényes UTF-8 szöveg." => "The filename is not valid UTF-8.",
        "A CAB-bejegyzés nem nyitható meg." => "Cannot open the CAB entry.",
        "A CAB-bejegyzés sérült vagy nem olvasható." => "Damaged or unreadable CAB entry.",
        "Hiányos CPIO-fejléc." => "Incomplete CPIO header.",
        "Hibás CPIO-azonosító." => "Invalid CPIO signature.",
        "Hibás CPIO-mező." => "Invalid CPIO field.",
        "Érvénytelen hosszúságú CPIO-fájlnév." => "Invalid CPIO filename length.",
        "Hiányos CPIO-fájlnév." => "Incomplete CPIO filename.",
        "Érvénytelen CPIO-fájlnév." => "Invalid CPIO filename.",
        "Hibás CPIO-záróbejegyzés." => "Invalid CPIO trailer.",
        "Csonka CPIO-bejegyzés." => "Truncated CPIO entry.",
        "A CPIO-bejegyzés nem olvasható." => "Cannot read the CPIO entry.",
        "Sérült CPIO-fájl. Az ellenőrző összeg hibás." => "CPIO checksum mismatch.",
        "Hiányos RAR-kötetsorozat." => "Incomplete RAR volume set.",
        "Hiányzó RAR-kötet." => "Missing RAR volume.",
        "Hiányos RAR-kötet." => "Incomplete RAR volume.",
        "Sérült RAR-kötet." => "Damaged RAR volume.",
        "Sérült RAR-fájl." => "Damaged RAR file.",
        "Jelszó szükséges a RAR-archívumhoz." => "Enter the password for this RAR archive.",
        "Hibás jelszó." => "Incorrect password.",
        "Hiányzó RAR-kötet. Helyezze az összes részt egy mappába." => {
            "Missing RAR volume. Put all parts in the same folder."
        }
        "A művelet megszakítva." => "Operation cancelled.",
        "Sérült vagy hiányos RAR-archívum." => "Damaged or incomplete RAR archive.",
        "Nem biztonságos RAR-bejegyzés." => "Unsafe RAR entry.",
        "Nem támogatott RAR-változat." => "Unsupported RAR variant.",
        "A RAR-bejegyzés túl sok erőforrást igényel." => {
            "The RAR entry requires too many resources."
        }
        "Érvénytelen RAR-beállítás." => "Invalid RAR setting.",
        "Nem hozható létre a RAR-archívum." => "Cannot create the RAR archive.",
        "A RAR-fájl olvasása vagy írása sikertelen." => "Cannot read or write the RAR file.",
        "A RAR-művelet sikertelen." => "RAR operation failed.",
        "Érvénytelen RAR-formátum." => "Invalid RAR format.",
        "A RAR-jelszó nem lehet üres." => "The RAR password cannot be empty.",
        "A RAR-kötet mérete nem lehet nulla." => "RAR volume size cannot be zero.",
        "Hiányzik a RAR-célmappa." => "Missing RAR destination folder.",
        "Érvénytelen RAR-fájlnév." => "Invalid RAR filename.",
        "A RAR-bejegyzés tömörített mérete meghaladja a 8 GiB-os memóriakorlátot." => {
            "The compressed RAR entry exceeds the 8 GiB memory limit."
        }
        "Érvénytelen RAR-kötetútvonal." => "Invalid RAR volume path.",
        "A lezárt RAR-kötet meghaladja a megadott méretet." => {
            "The finished RAR volume exceeds the specified size."
        }
        "Érvénytelen RAR-kötetnév." => "Invalid RAR volume name.",
        "Már létezik ilyen nevű RAR-kötet." => "A RAR volume with this name already exists.",
        "A RAR-kötetnek közönséges fájlnak kell lennie." => {
            "A RAR volume must be a regular file."
        }
        "Sérült vagy hiányos a RAR-archívum fejléce." => "Damaged or incomplete RAR header.",
        "Hiányzik egy korábbi RAR-kötet." => "An earlier RAR volume is missing.",
        "A RAR hivatkozást vagy különleges fájlt tartalmaz." => {
            "The RAR archive contains a link or special file."
        }
        "A RAR különleges Unix-fájlt tartalmaz." => {
            "The RAR archive contains a special Unix file."
        }
        "Hiányos a kibontott RAR-fájl." => "The extracted RAR file is incomplete.",
        "A forrásfájl mérete időközben megváltozott." => "Source file size changed.",
        "A forrásfájl megrövidült." => "The source file became shorter.",
        "A 7z-író előkészítése sikertelen." => "Cannot initialize the 7z writer.",
        "Az üres elem rögzítése sikertelen." => "Cannot write the empty entry.",
        "A 7z-adatblokk írása sikertelen." => "Cannot write the 7z data block.",
        "A 7z-archívum lezárása sikertelen." => "Cannot finish the 7z archive.",
        "A 7z megnyitásához jelszó szükséges." => {
            "Enter the password to open this 7z archive."
        }
        "Hibás jelszó vagy sérült 7z-archívum." => "Incorrect password or damaged 7z archive.",
        "A 7z-fájl meghaladja a memóriahatárt." => "The 7z file exceeds the memory limit.",
        "Nem támogatott 7z-kódolás." => "Unsupported 7z encoding.",
        "Sérült 7z-archívum, hibás ellenőrző összeg." => "7z archive checksum mismatch.",
        "Nem olvasható a 7z-archívum." => "Cannot read the 7z archive.",
        "Nem olvasható vagy sérült a 7z-adatblokk." => "Unreadable or damaged 7z data block.",
        "A forrás nem közönséges fájl." => "The source must be a regular file.",
        "Érvénytelen pozíció a 7z-fájlban." => "Invalid position in the 7z file.",
        "A 7z-kötetnek legalább 32 bájtosnak kell lennie." => {
            "7z volumes must be at least 32 bytes."
        }
        "Túl sok 7z-kötet. Növeld a részméretet." => {
            "Too many 7z volumes. Increase the part size."
        }
        "A 7z első kötete csonka." => "The first 7z volume is truncated.",
        "Hibás 7z-fejléc." => "Invalid 7z header.",
        "A 7z-fejléc sérült." => "Damaged 7z header.",
        "Túl sok 7z-kötet." => "Too many 7z volumes.",
        "Túl nagy 7z-archívum." => "7z archive too large.",
        "A megadott kötet nem tartozik a 7z-archívumhoz." => {
            "This volume does not belong to the 7z archive."
        }
        "Csonka 7z-kötet." => "Truncated 7z volume.",
        "A formátum nem támogat több kötetet." => {
            "This format does not support multiple volumes."
        }
        "Nincs kijelölt fájl." => "No file selected.",
        "Ehhez a formátumhoz egyetlen fájl választható. Több elemhez használjon TAR-csomagot." => {
            "Select one file for this format. Use TAR for multiple items."
        }
        "Hiányzó fájlnév." => "Missing filename.",
        "A kiválasztott formátum nem TAR vagy önálló tömörítés." => {
            "Choose TAR or a single-file compression format."
        }
        "Túl nagy TAR-fejléc." => "TAR header too large.",
        "Hiányzik a TAR lezárása." => "Missing TAR trailer.",
        "Hibás vagy hiányos TAR-fejléc." => "Invalid or incomplete TAR header.",
        "A TAR hivatkozást vagy különleges fájlt tartalmaz." => {
            "The TAR archive contains a link or special file."
        }
        "Érvénytelen TAR-fájlnév." => "Invalid TAR filename.",
        "Hibás tömörített adatfolyam." => "Invalid compressed stream.",
        "Váratlan adat a TAR végén." => "Unexpected data at the end of the TAR archive.",
        "Hiányos a TAR lezárása." => "Incomplete TAR trailer.",
        "Sérült a tömörített adatfolyam." => "Damaged compressed stream.",
        "Nem sikerült kibontani a tömörített fájlt." => "Cannot extract the compressed file.",
        "Nem biztonságos elérési út az archívumban." => "Unsafe archive path.",
        "Érvénytelen vagy túl hosszú elérési út." => "Invalid or excessively long path.",
        "Üres fájlnév." => "Empty filename.",
        "Túl sok bejegyzés vagy túl nagy névjegyzék." => {
            "Too many entries or excessive total filename length."
        }
        "Nincs szülőmappa." => "Missing parent folder.",
        "Nincs elég szabad tárhely a kibontáshoz." => "Insufficient disk space for extraction.",
        "A kijelölt elem nem található az archívumban." => {
            "Selected item not found in the archive."
        }
        "Nincs aktív kimeneti fájl." => "No active output file.",
        "Méretkorlát vagy szabad tárhely túllépése." => {
            "Size limit exceeded or insufficient disk space."
        }
        "Nem közönséges fájl." => "Expected a regular file.",
        "A ZIP-jelszó nem lehet üres." => "The ZIP password cannot be empty.",
        "A ZIP-kötet mérete 64 KiB és 4 294 967 295 bájt közé essen." => {
            "Choose a ZIP volume size between 64 KiB and 4,294,967,295 bytes."
        }
        "Hiányzik a ZIP célmappája." => "Missing ZIP destination folder.",
        "A ZIP-archívum sérült vagy hiányos." => "Damaged or incomplete ZIP archive.",
        "Ismétlődő név a ZIP-ben." => "Duplicate ZIP entry name.",
        "A ZIP kibontásához jelszó szükséges." => {
            "Enter the password to extract this ZIP archive."
        }
        "Hibás ZIP-jelszó." => "Incorrect ZIP password.",
        "Nem olvasható a védett ZIP-bejegyzés." => "Cannot read the protected ZIP entry.",
        "Sérült vagy nem támogatott ZIP-bejegyzés." => "Damaged or unsupported ZIP entry.",
        "Hibás jelszó vagy sérült ZIP-adat." => "Incorrect password or damaged ZIP data.",
        "Érvénytelen ZIP-titkosítás." => "Invalid ZIP encryption metadata.",
        "Sérült ZIP-adat (CRC32)." => "Damaged ZIP data (CRC32 mismatch).",
        "A fájlminták beolvasása sikertelen." => "File sampling failed.",
        "Sikertelen ZIP-kibontás." => "ZIP extraction failed.",
        "Hiányos vagy hibás osztott ZIP-archívum." => "Incomplete or invalid split ZIP archive.",
        "Hibás vagy túl nagy ZIP-tartalomjegyzék." => "Invalid or oversized ZIP directory.",
        "Túl sok ZIP-kötet." => "Too many ZIP volumes.",
        "Hiányos vagy hibás ZIP-kötetsorozat." => "Incomplete or invalid ZIP volume set.",
        "Hiányos vagy hibás ZIP-archívum." => "Incomplete or invalid ZIP archive.",
        "A zárókötet nem tartozik ehhez a ZIP-sorozathoz." => {
            "The final volume does not belong to this ZIP set."
        }
        "A ZIP fejléc nagyobb a kötetnél." => "ZIP header exceeds volume size.",
        "Túl sok ZIP-kötet. Növeld a részméretet." => {
            "Too many ZIP volumes. Increase the part size."
        }
        _ => {
            if let Some(paths) = message.strip_prefix("Ütköző elérési utak: ") {
                return format!("Conflicting paths: {}", paths.replacen(" és ", " and ", 1));
            }
            for (prefix, suffix, replacement) in [
                ("Nem olvasható: ", "", "Cannot read: "),
                (
                    "Hivatkozás vagy különleges fájl nem csomagolható: ",
                    "",
                    "Cannot archive a link or special file: ",
                ),
                ("Nem támogatott fájlnév: ", "", "Unsupported filename: "),
                ("A mappa nem listázható: ", "", "Cannot list folder: "),
                (
                    "A névhez már tartozik egy archívumrész: ",
                    ". Válasszon másik nevet.",
                    "An archive part already uses this name. Choose another name: ",
                ),
                (
                    "Már létezik: ",
                    ". Válasszon másik nevet vagy célmappát.",
                    "Choose a different name or destination. Already exists: ",
                ),
                ("Sikertelen mentés: ", "", "Could not save: "),
                (
                    "A mentés megszakadt. Ellenőrizze ezeket a részeket: ",
                    "",
                    "Saving was interrupted. Check these parts: ",
                ),
                (
                    "Hivatkozás vagy különleges fájl nem bontható ki: ",
                    "",
                    "Cannot extract a link or special file: ",
                ),
                ("Nem olvasható a forrás: ", "", "Cannot read source: "),
                (
                    "A forrásmappa megváltozott: ",
                    "",
                    "Source folder changed: ",
                ),
                ("A forrásfájl megváltozott: ", "", "Source file changed: "),
                ("A forrás megváltozott: ", "", "Source changed: "),
                (
                    "Nem támogatott 7z-bejegyzés: ",
                    "",
                    "Unsupported 7z entry: ",
                ),
                (
                    "Nem hozható létre a 7z-fájl: ",
                    "",
                    "Cannot create 7z file: ",
                ),
                (
                    "Hiányzó vagy nem olvasható 7z-fájl: ",
                    "",
                    "Missing or unreadable 7z file: ",
                ),
                (
                    "Hiányzó vagy nem elérhető 7z-kötet: ",
                    "",
                    "Missing or inaccessible 7z volume: ",
                ),
                ("Érvénytelen 7z-kötet: ", "", "Invalid 7z volume: "),
                (
                    "A forrás nem szabályos fájl: ",
                    "",
                    "Source is not a regular file: ",
                ),
                ("A mappa megváltozott: ", "", "Folder changed: "),
                ("A fájl mérete megváltozott: ", "", "File size changed: "),
                ("Csonka bejegyzés: ", "", "Truncated entry: "),
                (
                    "Hiányos vagy hibás fájl: ",
                    "",
                    "Incomplete or invalid file: ",
                ),
                ("Nem hozható létre: ", "", "Cannot create: "),
                ("Nem olvasható a fájl: ", "", "Cannot read file: "),
                (
                    "A fájl mérete időközben megváltozott: ",
                    "",
                    "File size changed: ",
                ),
                (
                    "A ZIP feldolgozószálai nem indíthatók: ",
                    "",
                    "Cannot start ZIP workers: ",
                ),
                (
                    "Nem támogatott ZIP-fájltípus: ",
                    "",
                    "Unsupported ZIP file type: ",
                ),
                ("Sérült ZIP-mappa: ", "", "Damaged ZIP folder: "),
                ("Hiányzó ZIP-kötet: ", "", "Missing ZIP volume: "),
                ("Érvénytelen ZIP-kötet: ", "", "Invalid ZIP volume: "),
                (
                    "Nem nyitható meg a ZIP-fájl vagy a zárókötet: ",
                    "",
                    "Cannot open ZIP file or final volume: ",
                ),
            ] {
                if let Some(value) = message
                    .strip_prefix(prefix)
                    .and_then(|s| s.strip_suffix(suffix))
                {
                    return format!("{replacement}{value}");
                }
            }
            message
        }
    }
    .to_owned()
}
#[test]
fn keep_paths_and_nested_errors() {
    let error = anyhow::anyhow!("Hibás jelszó.").context("Nem olvasható: /tmp/Árvíz.zip");
    assert_eq!(
        english("Nem olvasható: /tmp/Árvíz.zip"),
        "Cannot read: /tmp/Árvíz.zip"
    );
    assert_eq!(
        describe(&error),
        "Cannot read: /tmp/Árvíz.zip: Incorrect password."
    );
}
