# 紙匣 Papertray

[繁體中文](https://github.com/jyli0828/papertray#readme) | **English**

<img src="icons/icon.svg" alt="" width="80" align="right">

**A handy toolkit for PDFs and images that runs in your browser. Your files are never uploaded to any server, and it works offline.**

Merge, split, edit, sign, fill in forms, recognise text (OCR), remove or add passwords, compress, lay out ID copies and ID photos: the everyday PDF chores, all done in one web page. The interface is in Traditional Chinese and built around situations common in Taiwan: national ID numbers, ROC (Minguo) calendar dates, password-protected bills and statements, 2-inch photos, and photo printing at convenience stores.

## Getting started

| Option | How | Best for |
|---|---|---|
| **Online** | Open https://jyli0828.github.io/papertray/ ; use "安裝" (Install) in the address bar or the page header to install it as an app | Most people; once installed it works offline, and files are still never uploaded |
| Local server (recommended) | In the project folder run `node tools/serve.mjs` (or `python -m http.server 8000`), then open http://localhost:8000 in Chrome or Edge | Everyday use: every feature, fastest, no network needed |
| Open the file directly | Double-click `index.html` | A quick one-off; needs a network connection (PDF.js loads from a CDN), slower with large files, and **OCR does not work** (browsers do not let a page opened from disk start workers or load ES modules) |
| Single-file version | Run `python tools/build.py` and send `dist/紙匣.html` to someone | Sharing with people who don't want the whole project; libraries load from a CDN instead, so it needs a network connection |

## Tools

Tool names in the interface are in Chinese; they are given in brackets.

| Category | Tool | What it does |
|---|---|---|
| Organise pages | Merge (合併) | Join several PDFs or images into one, optionally taking only some pages; **keeps bookmarks** and adds one bookmark per file; **interleave duplex scans** puts a fronts file and a backs file back in order |
| | Split (拆分) | By page ranges, every N pages, or one file per page |
| | Edit (編輯) | Reorder, rotate, delete, duplicate and insert pages; add text, signatures and annotations; page numbers, headers and footers; **select blank pages automatically** |
| | Resize (調整尺寸) | Make every page A4 or another paper size, or trim white margins |
| Fill & sign | Sign (簽名) | Draw or upload a signature, apply it to several pages, and add today's date (Western or ROC calendar) |
| | Fill forms (填表單) | Fill in PDF form fields directly, with Chinese text displayed correctly; can flatten the result |
| Privacy & security | Passwords (密碼) | Remove the password or printing restrictions from bills and statements; add an AES-256 password to a PDF |
| | Watermark (加浮水印) | Text or image, centred, tiled or in the corners |
| Convert | Compress (壓縮) | Keep the text or turn each page into an image; can target a size limit (e.g. under 2 MB) |
| | Images to PDF (圖片轉 PDF) | Combine JPG, PNG and HEIC into a PDF; photographed documents can be straightened and have shadows removed |
| | PDF to images (PDF 轉圖片) | Save each page as JPG/PNG, or extract the text |
| | OCR (文字辨識) | Recognise Traditional Chinese and English in scans and photos, producing a **searchable PDF** or a text file |
| ID documents | ID copy (證件影印) | Crop and straighten photos of both sides of an ID card, lay them out at actual size on one A4 page, and stamp a note such as "for ○○ use only" |
| | ID photo (證件照) | Crop a headshot to 2-inch, 1-inch and other sizes, and fill a 4×6 photo sheet or an A4 page |
| Images | Image tools (圖片工具) | Compress, downsize and convert formats, several images at once |
| | Remove watermark (去浮水印) | Paint over it and the background is filled in automatically |

Every tool has a "用範例試試" (Try with a sample) button, so you can see what it does without preparing a file. Full details are in [docs/features.md](docs/features.md) (in Chinese).

**Finding a tool**: Papertray opens on the "全部工具" (All tools) home page; drop a file there and it suggests suitable tools. Press Ctrl+K to search tools by typing. Next time, it reopens the tool you last used.

**In every tool**: preview the result first and download only when you are happy with it; pass a result straight on to the next tool with "接著處理" (Continue with); paste screenshots or files with Ctrl+V; cancel while processing; on phones, long-press and drag to reorder.

## Privacy

- Files are processed only in your browser. Papertray has no server: nothing is uploaded and nothing is logged.
- The libraries it needs are all in `lib/` (the online version loads them from the same site), and each is loaded only the first time a feature needs it. The only outside connection is Google Fonts; offline, your computer's built-in fonts are used instead and every feature still works. The exception is opening `index.html` by double-clicking: the browser won't let a page load PDF.js (an ES module) or read neighbouring files from disk, so PDF.js comes from cdnjs, and character maps and image decoders come from jsdelivr (only file names are sent, never your files).
- Once installed as an app or opened from the online version, Papertray is kept in the browser's cache and works offline; OCR, passwords and HEIC need to be used once while online first.
- The only things stored in this computer's browser are: signatures, the note text for ID copies, the date format, the "download automatically when done" setting and the tool you last used. The single-file version also caches OCR language data so it doesn't have to download it again.

## Limitations

- Developed and tested on the latest Chrome and Edge; other browsers mostly work but have not been fully tested.
- OCR cannot read handwriting; blurry, skewed or dark photos give more errors.
- Form filling does not support XFA dynamic forms.
- ID photos do not remove the background or find the face automatically; line the photo up with the guides yourself. The requirements of the issuing agency always take precedence.

## Development

No build step and no packages to install (just Node 22 or later; Python 3 for bundling and generating icons): save your change and reload the browser to see it. The one exception is the Rust version of the watermark-removal fill in `tools/inpaint/`: after changing it, rebuild with Rust (`sh tools/inpaint/build.sh`). The built `js/inpaint-wasm.js` is under version control, so you normally don't need Rust.

```powershell
node tools/serve.mjs           # Run locally at http://localhost:8000 (no caching)
node tests/run.mjs             # Automated tests (Node 22+, Chrome or Edge), about two and a half minutes
python tools/build.py          # Bundle into a single file, dist/紙匣.html
```

After a push to `main`, GitHub Actions runs the automated tests in all three ways of opening the page and publishes to GitHub Pages only if they all pass (about 3 minutes; see `.github/workflows/test.yml`). To run the tests on Linux, install Chinese fonts first (e.g. `fonts-noto-cjk`). How to add a tool or fix a bug, and the conventions to follow, are in [docs/development.md](docs/development.md) (in Chinese).

```
index.html      The page: header, tool bar, one section per tool
css/            Styles (including dark mode)
js/             Code, one file per tool; core.js is the shared foundation
lib/            Local copies of third-party libraries (PDF, OCR, passwords, HEIC)
icons/          Site and app icons
sw.js           Offline use; manifest.webmanifest makes it installable as an app
tests/          Browser automation tests
tools/          Scripts for the local server, bundling, generating icons, etc.; inpaint/ is the Rust watermark-removal fill (compiled to WebAssembly)
docs/           Documentation
.github/        GitHub Actions: tests and publishing
.claude/        Claude Code settings: checks on edit, full test run, benchmarks, library updates
```

## Documentation

These documents are in Chinese.

- [docs/features.md](docs/features.md): full description of every tool
- [docs/development.md](docs/development.md): architecture, file layout, adding a tool, tests, bundling and publishing, memory management
- [docs/third-party.md](docs/third-party.md): libraries and fonts used, their versions and licences

## License

Papertray's code is released under the [MIT License](LICENSE), by Jun-Yan Li. The third-party libraries in `lib/` and the interface fonts have their own licences; see [docs/third-party.md](docs/third-party.md).
