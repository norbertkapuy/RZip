# RZip user guide

[Build and run RZip](../README.md#build-and-run) · [Supported formats](../README.md#formats)

## Finder shortcuts

Open RZip from Applications once. In Finder, select one or more local files or folders and right-click the selection. Clicking empty space opens a different menu. Finder uses your preferred system language even if you changed the language inside RZip.

| Choose | What happens |
| --- | --- |
| **Compress with RZip…** | Review the name, destination, format, password and volume settings before starting. You can include an existing archive. |
| **RZip → Compress to ZIP** | Start a ZIP beside the first selected item using your saved compression level. |
| **RZip → Compress to 7Z** | Start a 7z archive in the same location. Both quick commands create one archive without a password or splitting. |
| **RZip → Compress with Password…** | Enter the password twice and check the format. RZip switches to ZIP if your default format cannot use passwords. |
| **RZip → Extract Here** | Unpack one archive directly into its current folder. If a top-level name already exists, extraction stops. Existing folders are never merged. |
| **RZip → Extract to Folder…** | Choose a parent folder. RZip creates a new subfolder named after the archive, adding a suffix if needed. |

For a split archive, select only the [entry file](#split-large-archives) indicated in the volume table. To preview contents or extract selected entries, use **Open With → RZip** instead. Finder’s own **Compress** command remains available.

### If the commands are missing

1. Check that you launched the copy in Applications and ejected the installer image.
2. In System Settings, search for **Extensions** and enable **RZip** under **Finder**. On older versions, look in **System Preferences → Extensions → Finder**.
3. Reopen the Finder window and right-click a local file. You can still use **Services → Compress with RZip…** or **⌘N** in RZip. If an operation is already running, wait for it to finish and try again.

The extension passes the command and selected paths through a temporary file in its own container. RZip removes the file after reading it. Passwords are entered in RZip.

## Set your preferences

Choose **RZip → Settings…** (⌘,) when no operation is running. Select **Save** to apply the language immediately. The other defaults apply the next time you create an archive. **Cancel** or Escape discards your changes.

| Setting | Default | What to choose |
| --- | --- | --- |
| Language | English | Select **Magyar** for Hungarian. To switch back, choose **RZip → Beállítások… → Nyelv → English**, then **Mentés**. |
| Archive format | ZIP | Choose ZIP, 7z, RAR, TAR or a compressed TAR format. Single-file formats are available when you select one file. |
| Compression level | Balanced | Choose Fast to prioritize speed or Strong to prioritize size. Plain TAR stores files without compression. |
| Split mode | Multiple volumes | Use Independent archives if each package must open separately. |
| Part size | 2 GB | Choose 100 MB, 500 MB, 1 GB, 2 GB or 4 GB. You can enter a custom value for an individual archive. |

Splitting and password protection start off for each archive. The app stores your preferences locally and does not save archive passwords in them. Finder, permission prompts and standard system controls use macOS language settings.

## Create an archive

1. Choose **New Archive…** (⌘N) and select files or folders. You can also drop items on the window or Dock icon, or select them in Finder and choose **Compress with RZip…** from the shortcut menu.
2. Use **Files…** to review your selection and add items. Enter a name without the extension. Check the destination and choose **Change…** to save elsewhere.
3. Choose the format. For ZIP, 7z or RAR, turn on **Password protection** if needed and enter the same password twice. ZIP filenames may remain visible. Password-protected 7z and RAR5 archives created here also protect the file list.
4. To change the compression level for this archive, expand **More Options**. Choose **Compress**. If the name is taken, review the suggested name before saving.
5. Choose **Show in Finder** to locate the result. Press ⌘1 to return home.

Dropping one recognized archive opens it for extraction. Use **New Archive…** or **Compress with RZip…** to include an existing archive in a new one.

## Split large archives

Turn on **Split archive** for ZIP, 7z or RAR. Select a mode and choose a preset or enter a size and unit. The minimum is 65,536 bytes. Units are decimal, so 1 MB equals 1,000,000 bytes. A part can be smaller than the limit.

**Multiple volumes** can split a single large file across parts. Keep the entire set in one folder and open the file shown below.

| Format | File to open |
| --- | --- |
| ZIP | Final `.zip` |
| 7z | First `.7z.001` |
| RAR | First numbered `.part…rar` |

**Independent archives** creates separate numbered packages such as `Photos_001.zip`. Each file must fit in one package after compression. If a file is too large, choose **Increase Size** to adjust the limit, **Use Volumes** to retry as a volume set, or **Cancel**. Use a new base name if an earlier set already exists.

## Extract files

1. Choose **Open Archive…** (⌘O) or **Open With → RZip** in Finder. For a volume set, use the table above.
2. Check the destination and new folder name. Choose **Extract All** for the entire archive. To extract specific items, expand **Contents**, check files or folders and choose **Extract Selected**. Selecting a folder includes its contents. Relative paths are preserved.
3. Enter the password if prompted. An encrypted file list requires the password before you can browse. When extraction finishes, choose **Show in Finder**.

If macOS asks for access to Desktop, Documents or Downloads, respond to the system prompt. Opening a file or cancelling an operation may wait for this response. macOS manages Finder services and default file associations.

## Limits

- Use regular files and folders. RZip rejects links, special files and conflicting paths. It does not fully restore ownership, executable permissions or extended attributes. Use a dedicated backup tool for system and application recovery.
- Split ZIP creation may require temporary storage of roughly twice the archive size. Each ZIP volume can hold up to 4,294,967,295 bytes. A set supports up to 65,535 volumes. The ZIP index limit is 192 MiB. A forced shutdown can leave a partial set.
- Buffered RAR entries generally have an 8 GiB compressed size limit per file. Older solid archives and stored RAR5 entries have different limits.
- The 7z reader limits header and decoder memory to 512 MiB each. Zstd and Brotli filters inside 7z are disabled. Standalone ZST files are supported.
- The XAR table of contents limit is 128 MiB. Archives are limited to one million paths and 128 MiB of combined names.

Choose **RZip → Licenses and Source Code…** to find third-party notices and the [CAB and Bzip2 rebuild guide](CAB.md).
