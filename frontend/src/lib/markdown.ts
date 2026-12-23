import { marked } from "marked";
import DOMPurify from "dompurify";
import hljs from "highlight.js/lib/common";

export interface TocEntry {
  id: string;
  text: string;
  level: number;
}

/** Syntax-highlighted fenced code blocks; unknown languages render as plain text. */
function highlightCode(code: string, lang: string): string {
  if (lang && hljs.getLanguage(lang)) {
    try {
      return hljs.highlight(code, { language: lang, ignoreIllegals: true }).value;
    } catch {
      // Fall through to plain escaped output.
    }
  }
  return code
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

/** Highlights plain code text for the given language, escaping HTML. */
export function highlightPlain(code: string, lang: string): string {
  return highlightCode(code, lang);
}

/** Converts Markdown to sanitized HTML with highlighted code blocks and heading ids. */
export function renderMarkdown(markdown: string): string {
  const raw = marked.parse(markdown, {
    async: false,
    breaks: true,
    gfm: true
  }) as string;
  const sanitized = DOMPurify.sanitize(raw, {
    ADD_ATTR: ["target", "rel", "loading"]
  });
  if (typeof DOMParser === "undefined") return sanitized;
  const doc = new DOMParser().parseFromString(sanitized, "text/html");
  let counter = 0;
  for (const pre of doc.querySelectorAll("pre")) {
    const code = pre.querySelector("code");
    if (!code) continue;
    const cls = code.getAttribute("class") ?? "";
    const match = cls.match(/language-([\w-]+)/);
    const lang = match ? match[1] : "";
    const text = code.textContent ?? "";
    code.innerHTML = highlightCode(text, lang);
    code.setAttribute("class", `hljs${lang ? ` language-${lang}` : ""}`);
    void counter;
  }
  return doc.body.innerHTML;
}

/** Extracts a table of contents from rendered HTML headings (h2/h3). */
export function extractToc(html: string): TocEntry[] {
  if (typeof DOMParser === "undefined") return [];
  const doc = new DOMParser().parseFromString(html, "text/html");
  const entries: TocEntry[] = [];
  let idx = 0;
  for (const heading of doc.querySelectorAll("h2, h3")) {
    const text = (heading.textContent ?? "").trim();
    if (!text) continue;
    const id = heading.id || `yomi-h-${idx++}`;
    heading.id = id;
    entries.push({
      id,
      text,
      level: heading.tagName === "H2" ? 2 : 3
    });
  }
  return entries;
}

/** Adds heading ids to the given HTML string so TOC links anchor correctly. */
export function withHeadingIds(html: string): { html: string; toc: TocEntry[] } {
  if (typeof DOMParser === "undefined") return { html, toc: [] };
  const doc = new DOMParser().parseFromString(html, "text/html");
  const toc: TocEntry[] = [];
  let idx = 0;
  for (const heading of doc.querySelectorAll("h2, h3")) {
    const text = (heading.textContent ?? "").trim();
    if (!text) continue;
    const id = `yomi-h-${idx++}`;
    heading.id = id;
    toc.push({ id, text, level: heading.tagName === "H2" ? 2 : 3 });
  }
  return { html: doc.body.innerHTML, toc };
}
