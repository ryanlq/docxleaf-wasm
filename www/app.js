// Browser demo: parse a local .docx into the Document AST via docxleaf-wasm.
import init, { docx_to_ast, docx_to_markdown_with_options, version } from './pkg/docxleaf_wasm.js';

await init();

const $ = id => document.getElementById(id);
const drop = $('drop'), fileInput = $('file'), status = $('status');
const btnAst = $('btnAst'), btnMd = $('btnMd');
const outAst = $('outAst'), outMd = $('outMd');

let bytes = null; // Uint8Array of the chosen file

drop.addEventListener('click', () => fileInput.click());
drop.addEventListener('dragover', e => { e.preventDefault(); drop.classList.add('drag'); });
drop.addEventListener('dragleave', () => drop.classList.remove('drag'));
drop.addEventListener('drop', e => {
  e.preventDefault();
  drop.classList.remove('drag');
  if (e.dataTransfer.files[0]) loadFile(e.dataTransfer.files[0]);
});
fileInput.addEventListener('change', () => {
  if (fileInput.files[0]) loadFile(fileInput.files[0]);
});

function loadFile(file) {
  bytes = null;
  btnAst.disabled = btnMd.disabled = true;
  setStatus(`读取 ${file.name}（${file.size} 字节）…`);
  file.arrayBuffer().then(buf => {
    bytes = new Uint8Array(buf);
    btnAst.disabled = btnMd.disabled = false;
    setStatus(`已加载 docxleaf-wasm v${version()}，点击「解析为 AST」`);
    outAst.textContent = '点击「解析为 AST」查看 Document AST';
    outMd.textContent = '点击「渲染 Markdown」查看 CommonMark 输出';
  }).catch(err => setStatus(`读取失败：${err}`, true));
}

function setStatus(text, isErr = false) {
  status.textContent = text;
  status.className = isErr ? 'err' : '';
}

$('btnAst').addEventListener('click', () => {
  if (!bytes) return;
  setStatus('解析中…');
  try {
    const t0 = performance.now();
    const ast = docx_to_ast(bytes);
    const ms = (performance.now() - t0).toFixed(1);
    outAst.textContent = JSON.stringify(ast, null, 2);
    const n = ast.blocks.length;
    setStatus(`解析完成：${n} 个顶层块 · ${ms} ms`);
    switchTab('ast');
  } catch (e) {
    setStatus(`解析失败：${e.message || e}`, true);
  }
});

$('btnMd').addEventListener('click', () => {
  if (!bytes) return;
  setStatus('渲染中…');
  try {
    const t0 = performance.now();
    const md = docx_to_markdown_with_options(bytes, {
      imageStrategy: 'embedded',   // 图片转 base64，独立可显示
      emitMathBlocks: false,       // 数学块降级为纯文本
      trim: true,
      normalizeLigatures: true,
    });
    const ms = (performance.now() - t0).toFixed(1);
    outMd.textContent = md;
    setStatus(`渲染完成：${md.length} 字符 · ${ms} ms`);
    switchTab('md');
  } catch (e) {
    setStatus(`渲染失败：${e.message || e}`, true);
  }
});

document.querySelectorAll('.tabs button').forEach(btn =>
  btn.addEventListener('click', () => switchTab(btn.dataset.tab)));

function switchTab(name) {
  document.querySelectorAll('.tabs button').forEach(b =>
    b.classList.toggle('on', b.dataset.tab === name));
  document.querySelectorAll('.pane').forEach(p =>
    p.classList.toggle('on', p.id === `pane-${name}`));
}
