'use strict';
/* ================= IMAGE TOOLS: compress, resize, convert ================= */
const itool = { items: [] };
const IT_EXT = { 'image/jpeg': 'jpg', 'image/png': 'png', 'image/webp': 'webp' };
async function addImgTool(files) {
  files = await prepImages(files);
  const pics = await mapLimit(files, LIST_DECODES, f => isImage(f) ? listPicture(f) : null); // see img2pdf.js
  files.forEach((f, i) => {
    const { value: p, error } = pics[i];
    if (error) toast(tx('「{name}」無法讀取，圖片可能已損壞。', { name: f.name }), 'err');
    else if (!p) toast(tx('「{name}」不是支援的圖片格式', { name: f.name }), 'err');
    else itool.items.push({ id: uid(), name: f.name, file: f, size: f.size, w: p.w, h: p.h, url: p.url, out: null });
  });
  renderImgTool();
}
/* The settings, read once per run so every picture of a batch gets the same ones. */
const itOpts = () => ({ fmt: $('#it-fmt').value, q: +$('#it-q').value, size: $('#it-size').value, v: Math.max(1, +$('#it-size-v').value || 0) });
function itOutMime(it, o = itOpts()) {
  const f = o.fmt;
  if (f === 'jpg') return 'image/jpeg';
  if (f === 'png') return 'image/png';
  if (f === 'webp') return 'image/webp';
  const t = it.file.type;
  return t === 'image/jpeg' || t === 'image/webp' ? t : /\.jpe?g$/i.test(it.name) ? 'image/jpeg' : 'image/png';
}
function itTargetSize(it, o = itOpts()) {
  const mode = o.size, v = o.v;
  let k = 1;
  if (mode === 'long') k = Math.min(1, v / Math.max(it.w, it.h));
  else if (mode === 'pct') k = Math.min(1, v / 100);
  return [Math.max(1, Math.round(it.w * k)), Math.max(1, Math.round(it.h * k))];
}
function renderImgTool() {
  const list = $('#it-list'); list.innerHTML = '';
  itool.items.forEach(it => {
    const li = document.createElement('li'); li.className = 'file-row'; li.dataset.id = it.id;
    const [tw, th] = itTargetSize(it);
    const after = it.out ? ` → ${it.out.w} × ${it.out.h} · ` + (it.out.size < it.size
        ? tx('{size}（−{pct}%）', { size: fmtSize(it.out.size), pct: Math.round((1 - it.out.size / it.size) * 100) })
        : tx('{size}（沒有變小）', { size: fmtSize(it.out.size) }))
      : (tw !== it.w ? ` → ${tw} × ${th}` : '');
    li.innerHTML = `<img class="img-thumb" alt="" draggable="false"><span></span>
      <div class="file-main"><div class="file-name"></div><div class="file-meta">${it.w} × ${it.h} px · ${fmtSize(it.size)}${after}</div></div>
      <div class="row-btns"><button class="icon-btn danger" data-act="remove" aria-label="${tx('移除')}">${ICON.x}</button></div>`;
    li.querySelector('img').src = it.url; li.querySelector('.file-name').textContent = it.name;
    list.append(li);
  });
  const n = itool.items.length;
  $('#it-empty').hidden = n > 0; setJobButton($('#it-go'), { disabled: !n });
  $('#it-zip-field').hidden = n < 2;
  $('#it-summary').textContent = n ? tx('{n} 張 · 共 {size}', { n, size: fmtSize(itool.items.reduce((s, x) => s + x.size, 0)) }) : '';
  const mode = $('#it-size').value;
  $('#it-size-wrap').hidden = mode === 'orig';
  $('#it-size-label').textContent = tx(mode === 'pct' ? '縮放比例（%）' : '最長邊（px）');
  const allPng = $('#it-fmt').value === 'png' || ($('#it-fmt').value === 'keep' && itool.items.length && itool.items.every(it => itOutMime(it) === 'image/png'));
  $('#it-q-wrap').style.opacity = allPng ? .45 : 1; $('#it-q').disabled = allPng;
}
$('#it-list').addEventListener('click', e => {
  const b = e.target.closest('[data-act="remove"]'); if (!b) return;
  if (toolBusy($('#panel-imgtool'), '正在處理，請等完成（或按「取消」）再調整清單')) return;
  const i = itool.items.findIndex(x => x.id === b.closest('.file-row').dataset.id);
  URL.revokeObjectURL(itool.items[i].url); itool.items.splice(i, 1); renderImgTool();
});
/* A setting changed: earlier results no longer match it, and a run under way stops. */
function itSettingsChanged() {
  cancelJob($('#it-go'));
  itool.items.forEach(it => { it.out = null; }); renderImgTool();
}
['#it-fmt', '#it-q', '#it-size', '#it-size-v'].forEach(s => $(s).addEventListener('input', itSettingsChanged));
$('#it-size').addEventListener('change', () => { $('#it-size-v').value = $('#it-size').value === 'pct' ? 50 : 1920; itSettingsChanged(); });
async function processImage(it, o) {
  const mime = itOutMime(it, o), [w, h] = itTargetSize(it, o);
  const bmp = await createImageBitmap(it.file);
  const cv = document.createElement('canvas'); cv.width = w; cv.height = h;
  const ctx = cv.getContext('2d'); ctx.imageSmoothingQuality = 'high';
  if (mime === 'image/jpeg') { ctx.fillStyle = '#fff'; ctx.fillRect(0, 0, w, h); } // JPEG has no transparency
  ctx.drawImage(bmp, 0, 0, w, h); bmp.close && bmp.close();
  const blob = await canvasBlob(cv, mime, o.q);
  cv.width = cv.height = 0;
  if (!blob) throw new Error(tx('「{name}」無法輸出', { name: it.name }));
  // A browser without WebP encoding silently hands back PNG; name the file by what we really got.
  const ext = IT_EXT[blob.type] || 'png';
  return { blob, w, h, size: blob.size, name: stemName(it.name) + '.' + ext };
}
$('#it-go').addEventListener('click', e => runJob(e.currentTarget, tx('處理中…'), async check => {
  const o = itOpts();
  // The list as it was when the button was pressed, a few pictures at a time: decoding, scaling and encoding happen
  // off the page, so one picture at a time left most of the machine idle.
  const res = await mapLimit(itool.items.slice(), LIST_DECODES, async it => {
    check(); const out = await processImage(it, o);
    check(); it.out = out; renderImgTool(); return out; // a setting changed meanwhile: the result no longer matches it
  });
  const failed = res.find(r => r.error); if (failed) throw failed.error;
  const outs = res.map(r => r.value);
  check(); // a setting changed during the last picture
  if (o.fmt === 'webp' && outs.some(x => !/\.webp$/.test(x.name))) toast(tx('這個瀏覽器不支援輸出 WebP，已改存成 PNG'));
  if (outs.length === 1) {
    await deliver(new File([outs[0].blob], outs[0].name, { type: outs[0].blob.type }), 'image', 'imgtool');
    return;
  }
  const zip = zipWriter();
  for (const x of outs) await zip.add(x.name, x.blob);
  let zipName = ($('#it-zip').value || tx('圖片@檔名')).trim(); if (!/\.zip$/i.test(zipName)) zipName += '.zip';
  await deliver(new File([zip.blob()], zipName, { type: 'application/zip' }), 'zip', 'imgtool');
}).catch(failToast('處理失敗')));
bindInput($('#it-input'), addImgTool);
acceptFiles($('#panel-imgtool'), $('#it-drop'), addImgTool);
registerTarget('image', 'imgtool', tx('圖片工具'), addImgTool);
onSample($('#it-sample'), async () => {
  const files = [];
  for (let i = 0; i < 2; i++) {
    const w = i ? 3000 : 4000, h = i ? 4000 : 3000, cv = document.createElement('canvas'); cv.width = w; cv.height = h;
    const c = cv.getContext('2d'), g = c.createLinearGradient(0, 0, w, h);
    g.addColorStop(0, i ? '#1d4fb8' : '#0b7a6b'); g.addColorStop(1, i ? '#f2a65a' : '#ffd84d'); c.fillStyle = g; c.fillRect(0, 0, w, h);
    const img = c.getImageData(0, 0, w, h), d = img.data;
    const rnd = seededRandom(i + 1);
    for (let p = 0; p < d.length; p += 4) { const n = (rnd() - .5) * 30; d[p] += n; d[p + 1] += n; d[p + 2] += n; }
    c.putImageData(img, 0, 0);
    c.fillStyle = 'rgba(255,255,255,.85)'; c.font = `700 ${w / 10}px sans-serif`; c.fillText(`Photo ${i + 1}`, w * .08, h * .88);
    const blob = await canvasBlob(cv, 'image/jpeg', .95);
    files.push(new File([blob], `IMG_00${i + 1}.jpg`, { type: 'image/jpeg' }));
  }
  await addImgTool(files);
});
registerHolder('imgtool', () => itool.items.reduce((n, it) => n + it.size + (it.out ? it.out.size : 0), 0), () => {
  itool.items.forEach(it => URL.revokeObjectURL(it.url)); itool.items = []; renderImgTool();
});
