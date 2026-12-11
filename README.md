# docxleaf-wasm

DOCX → Document AST 的 WebAssembly 构建，基于 [mathbook3948/docxleaf](https://github.com/mathbook3948/docxleaf)（纯 Rust DOCX 解析器）。

```
DOCX 文件 (浏览器本地)
      │
      ▼
  docxleaf (Rust, vendor 自上游)
      │  parse() → Document AST
      ▼
  docxleaf-wasm (wasm-bindgen 包装)
      │
      ▼
  浏览器 JS: docx_to_ast(bytes) → JS 对象
            docx_to_markdown(bytes) → CommonMark
```

## 构建

```sh
wasm-pack build crates/docxleaf-wasm --target web
```

产物在 `pkg/`（`docxleaf_wasm.js` + `docxleaf_wasm_bg.wasm` + `.d.ts`），直接被网页引用。

## 浏览器用法

```html
<script type="module">
import init, { docx_to_ast, docx_to_markdown, docx_to_markdown_with_options } from './pkg/docxleaf_wasm.js';
await init(); // 加载 wasm

const bytes = new Uint8Array(await file.arrayBuffer());
const ast = docx_to_ast(bytes);       // Document AST，camelCase JS 对象
const md  = docx_to_markdown(bytes);  // 上游默认输出（相对路径图片、$$ 数学块）

// 带选项（推荐配置）：
const md2 = docx_to_markdown_with_options(bytes, {
  imageStrategy: 'embedded',      // 默认：图片转 base64 data URI，独立可显示
  emitMathBlocks: false,          // 默认：数学块降级为可读纯文本
  trim: true,                    // 默认：去掉首尾空行
  normalizeLigatures: true,       // 默认：ﬁ→fi 等连字还原
});
</script>
```

### MarkdownOptions

| 字段 | 取值 | 默认 | 说明 |
|---|---|---|---|
| `imageStrategy` | `"embedded"` / `"relativePath"` / `"omit"` | `embedded` | 图片策略：`embedded` 转 base64（`![alt][image-1]` + `[image-1]: data:image/png;base64,...`）；`relativePath` 包内路径；`omit` 跳过 |
| `emitMathBlocks` | `false` / `true` | `false` | `false` 时 display math 降级为纯文本（`\\frac{a}{b}`→`a/b`、`\\cdot`→`·`），不输出 `$$…$$` |
| `trim` | `true` / `false` | `true` | 去掉输出首尾空白行 |
| `normalizeLigatures` | `true` / `false` | `true` | 字体连字还原（ﬁ→fi、ﬂ→fl 等） |

`docx_to_markdown(bytes)` 保持上游默认，向后兼容；`docx_to_ast` 不变。

AST 结构（`crates/docxleaf/src/model.rs`，变体名即节点类型）：

- `Document`：`blocks` / `notes` / `comments` / `running`（页眉页脚）/ `sections` / `pictures`
- `Block`：`Paragraph` / `Table` / `Math` / `PageBreak` / `SectionEnd` / `Chapter` …
- `Paragraph`：`role`（body/heading/listItem/quote/code…）+ `inlines`
- `Inline`：`Text`（含 `TextStyle` 粗斜体等）/ `Link` / `Image` / `NoteRef` / `Math` / `Ruby` …
- `Table` → `Row` → `Cell`（含 colspan/rowspan）

## 改动说明（相对上游）

上游只公开 `to_markdown()`，内部 AST 是 `pub(crate)`。本项目把 `model` 模块公开、
全部 AST 类型加 `#[derive(serde::Serialize)]`（camelCase），并新增公开入口：

- `docxleaf::parse(bytes) -> Document` —— 只出 AST，不渲染 Markdown
- wasm 层 `docx_to_ast()` 用 `serde-wasm-bindgen` 序列化成纯 JS 对象
- `docx_to_markdown_with_options()`：输出整形选项（图片策略 / 数学块 / trim / 连字）
- 标题内不再加粗（`# Freehand` 而非 `# **Freehand**`）

其余解析逻辑（OOXML、CFB .doc、limits 防失控嵌套）原样保留，无 unsafe。

## 本地演示

```sh
node serve.mjs 8420   # 静态服务 www/
# 打开 http://127.0.0.1:8420/ ，拖入 .docx 即解析
```

`smoke.mjs` 为 Node 冒烟测试：`node smoke.mjs <file.docx> ...`（需先
`wasm-pack build --target nodejs --out-dir pkg_node`）。
